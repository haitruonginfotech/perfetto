// Cầu nối dart:ffi tới lõi Rust (libretrokit). Mọi hàm trả JSON {"ok":..,"data":..|"error":..}.
import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:typed_data';

import 'package:ffi/ffi.dart';

import 'models.dart';

class RkError implements Exception {
  final String message;
  RkError(this.message);
  @override
  String toString() => message;
}

typedef _StrFn = Pointer<Utf8> Function();
typedef _StrArgFn = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _IdFnC = Pointer<Utf8> Function(Int64);
typedef _IdFn = Pointer<Utf8> Function(int);
typedef _IdIntFnC = Pointer<Utf8> Function(Int64, Int32);
typedef _IdIntFn = Pointer<Utf8> Function(int, int);
typedef _IdStrFnC = Pointer<Utf8> Function(Int64, Pointer<Utf8>);
typedef _IdStrFn = Pointer<Utf8> Function(int, Pointer<Utf8>);
typedef _CmdFnC = Pointer<Utf8> Function(Pointer<Utf8>, Int64);
typedef _CmdFn = Pointer<Utf8> Function(Pointer<Utf8>, int);
typedef _FreeC = Void Function(Pointer<Utf8>);
typedef _Free = void Function(Pointer<Utf8>);
typedef _FrameC = Uint64 Function(Pointer<Uint8>, IntPtr, Pointer<Uint32>, Pointer<Uint32>);
typedef _Frame = int Function(Pointer<Uint8>, int, Pointer<Uint32>, Pointer<Uint32>);
typedef _ButtonsC = Uint32 Function();
typedef _Buttons = int Function();
typedef _InputSetC = Void Function(Int32, Uint32);
typedef _InputSet = void Function(int, int);

class Native {
  static final DynamicLibrary _lib = _open();

  static DynamicLibrary _open() {
    if (Platform.isIOS || Platform.isMacOS) return DynamicLibrary.process();
    if (Platform.isWindows) return DynamicLibrary.open('retrokit.dll');
    return DynamicLibrary.open('libretrokit.so');
  }

  static final _free = _lib.lookupFunction<_FreeC, _Free>('rk_free');
  static final _init = _lib.lookupFunction<_StrArgFn, _StrArgFn>('rk_init');
  static final _setSources = _lib.lookupFunction<_StrArgFn, _StrArgFn>('rk_set_sources');
  static final _systems = _lib.lookupFunction<_StrFn, _StrFn>('rk_systems');
  static final _scanStart = _lib.lookupFunction<_StrFn, _StrFn>('rk_scan_start');
  static final _scanStatus = _lib.lookupFunction<_StrFn, _StrFn>('rk_scan_status');
  static final _query = _lib.lookupFunction<_StrArgFn, _StrArgFn>('rk_query');
  static final _facets = _lib.lookupFunction<_StrFn, _StrFn>('rk_facets');
  static final _game = _lib.lookupFunction<_IdFnC, _IdFn>('rk_game');
  static final _setFavorite = _lib.lookupFunction<_IdIntFnC, _IdIntFn>('rk_set_favorite');
  static final _setSystem = _lib.lookupFunction<_IdStrFnC, _IdStrFn>('rk_set_system');
  static final _clearHistory = _lib.lookupFunction<_IdFnC, _IdFn>('rk_clear_history');
  static final _playStart = _lib.lookupFunction<_IdIntFnC, _IdIntFn>('rk_play_start');
  static final _playStatus = _lib.lookupFunction<_StrFn, _StrFn>('rk_play_status');
  static final _playCmd = _lib.lookupFunction<_CmdFnC, _CmdFn>('rk_play_cmd');
  static final _frameCopy = _lib.lookupFunction<_FrameC, _Frame>('rk_frame_copy');
  static final _inputButtons = _lib.lookupFunction<_ButtonsC, _Buttons>('rk_input_buttons');
  static final _inputSet = _lib.lookupFunction<_InputSetC, _InputSet>('rk_input_set');

  static dynamic _take(Pointer<Utf8> p) {
    final s = p.toDartString();
    _free(p);
    final m = jsonDecode(s);
    if (m is Map && m.containsKey('ok')) {
      if (m['ok'] == true) return m['data'];
      throw RkError('${m['error']}');
    }
    return m;
  }

  static dynamic _withStr(String s, Pointer<Utf8> Function(Pointer<Utf8>) f) {
    final p = s.toNativeUtf8();
    try {
      return _take(f(p));
    } finally {
      malloc.free(p);
    }
  }

  static void init(Map<String, dynamic> cfg) => _withStr(jsonEncode(cfg), _init);
  static void setSources(List<Map<String, dynamic>> s) => _withStr(jsonEncode(s), _setSources);
  static List<SystemInfo> systems() => [for (final j in _take(_systems()) as List) SystemInfo.fromJson(j)];
  static void scanStart() => _take(_scanStart());
  static ScanStatus scanStatus() => ScanStatus.fromJson(_take(_scanStatus()));
  static List<Game> query(Map<String, dynamic> f) => [for (final j in _withStr(jsonEncode(f), _query) as List) Game.fromJson(j)];
  static Facets facets() => Facets.fromJson(_take(_facets()));
  static Game game(int id) => Game.fromJson(_take(_game(id)));
  static void setFavorite(int id, bool fav) => _take(_setFavorite(id, fav ? 1 : 0));
  static void setSystem(int id, String? sys) => _withStr(sys ?? '', (p) => _setSystem(id, p));
  static void clearHistory([int id = -1]) => _take(_clearHistory(id));
  static void playStart(int id, {bool resume = false}) => _take(_playStart(id, resume ? 1 : 0));

  /// null khi không có game nào đang mở.
  static (int, PlayStatus)? playStatus() {
    final d = _take(_playStatus());
    if (d == null) return null;
    return (d['gameId'] as int, PlayStatus.fromJson(d['status']));
  }

  static String playCmd(String cmd, [int slot = 1]) => '${_withStr(cmd, (p) => _playCmd(p, slot))}';
  static int inputButtons() => _inputButtons();
  static void inputSet(int port, int mask) => _inputSet(port, mask);

  // ---- khung hình (nền tảng không có Surface riêng) ----
  static Pointer<Uint8>? _fbuf;
  static int _fcap = 0;
  static final Pointer<Uint32> _fw = calloc<Uint32>();
  static final Pointer<Uint32> _fh = calloc<Uint32>();

  /// (số thứ tự khung, rộng, cao, dữ liệu RGBA) hoặc null.
  static (int, int, int, Uint8List)? frame() {
    const need = 1024 * 1024 * 4;
    if (_fbuf == null) {
      _fbuf = calloc<Uint8>(need);
      _fcap = need;
    }
    final seq = _frameCopy(_fbuf!, _fcap, _fw, _fh);
    if (seq == 0) return null;
    final w = _fw.value, h = _fh.value;
    return (seq, w, h, Uint8List.fromList(_fbuf!.asTypedList(w * h * 4)));
  }
}
