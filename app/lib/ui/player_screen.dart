// Màn chơi: hình game (Texture trên Android; khung hình phần mềm trên iOS/máy tính), menu tạm dừng.
import 'dart:async';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../core/app_state.dart';
import '../core/models.dart';
import '../core/native.dart';
import '../core/platform.dart';
import 'theme.dart';

class PlayerScreen extends StatefulWidget {
  final AppState app;
  final Game game;
  final bool resume;
  const PlayerScreen({super.key, required this.app, required this.game, required this.resume});

  @override
  State<PlayerScreen> createState() => _PlayerScreenState();
}

class _PlayerScreenState extends State<PlayerScreen> with SingleTickerProviderStateMixin {
  int? _texture;
  ui.Image? _frame;
  int _frameSeq = 0;
  bool _decoding = false;
  PlayStatus? _status;
  String? _error;
  bool _running = false;
  bool _menu = false;
  bool _leaving = false;
  String? _toast;
  Timer? _toastTimer;
  Timer? _poll;
  Ticker? _ticker;
  StreamSubscription<String>? _events;
  (int, int)? _surfaceSize;
  final _menuFirst = FocusNode();
  final _keys = <LogicalKeyboardKey>{};

  @override
  void initState() {
    super.initState();
    _start();
  }

  Future<void> _start() async {
    _texture = await PlatformBridge.createSurface(640, 480);
    if (_texture == null) {
      // không có Surface riêng: lấy khung hình từ lõi mỗi nhịp màn hình
      _ticker = createTicker((_) => _pullFrame())..start();
      HardwareKeyboard.instance.addHandler(_desktopKeys);
    }
    _events = PlatformBridge.events.listen((e) {
      if (e == 'menu') {
        _menu ? _closeMenu() : _openMenu();
      } else if (e == 'pause' && _running && !_menu) {
        _openMenu();
      }
    });
    try {
      Native.playStart(widget.game.id, resume: widget.resume);
    } catch (e) {
      setState(() => _error = '$e');
      return;
    }
    _poll = Timer.periodic(const Duration(milliseconds: 120), (_) => _tick());
    if (mounted) setState(() {});
  }

  void _tick() {
    final r = Native.playStatus();
    if (r == null) return;
    final s = r.$2;
    if (s.state == 'error') {
      setState(() => _error = s.message);
      _poll?.cancel();
      PlatformBridge.setGameMode(false);
      return;
    }
    if (s.state == 'running' && !_running) {
      _running = true;
      if (!_menu) PlatformBridge.setGameMode(true);
    }
    // Select + Start trên tay cầm: mở menu
    if (_running && !_menu) {
      final b = Native.inputButtons();
      if ((b & (1 << 2)) != 0 && (b & (1 << 3)) != 0) _openMenu();
    }
    if (_status?.state != s.state || _status?.message != s.message || _status?.aspect != s.aspect || _status?.width != s.width) {
      setState(() => _status = s);
    } else {
      _status = s;
    }
  }

  void _pullFrame() {
    if (_decoding) return;
    final f = Native.frame();
    if (f == null || f.$1 == _frameSeq) return;
    _frameSeq = f.$1;
    _decoding = true;
    ui.decodeImageFromPixels(f.$4, f.$2, f.$3, ui.PixelFormat.rgba8888, (img) {
      _decoding = false;
      if (!mounted) return;
      final old = _frame;
      setState(() => _frame = img);
      // giải phóng khung cũ sau khi khung mới đã vẽ
      WidgetsBinding.instance.addPostFrameCallback((_) => old?.dispose());
    });
  }

  /// Máy tính: bàn phím -> tay cầm người 1 (mũi tên, Z=B, X=A, A=Y, S=X, Enter=Start, Shift phải=Select, Q/W=L/R).
  bool _desktopKeys(KeyEvent e) {
    if (_menu || !_running) return false;
    if (e is KeyDownEvent) _keys.add(e.logicalKey);
    if (e is KeyUpEvent) _keys.remove(e.logicalKey);
    if (e.logicalKey == LogicalKeyboardKey.escape && e is KeyDownEvent) {
      _openMenu();
      return true;
    }
    final map = {
      LogicalKeyboardKey.keyZ: 0, LogicalKeyboardKey.keyA: 1, LogicalKeyboardKey.shiftRight: 2, LogicalKeyboardKey.enter: 3,
      LogicalKeyboardKey.arrowUp: 4, LogicalKeyboardKey.arrowDown: 5, LogicalKeyboardKey.arrowLeft: 6, LogicalKeyboardKey.arrowRight: 7,
      LogicalKeyboardKey.keyX: 8, LogicalKeyboardKey.keyS: 9, LogicalKeyboardKey.keyQ: 10, LogicalKeyboardKey.keyW: 11,
    };
    var mask = 0;
    for (final k in _keys) {
      final b = map[k];
      if (b != null) mask |= 1 << b;
    }
    Native.inputSet(0, mask);
    return map.containsKey(e.logicalKey);
  }

  void _openMenu() {
    if (_menu || _leaving || !_running) return;
    try {
      Native.playCmd('pause');
    } catch (_) {}
    PlatformBridge.setGameMode(false);
    setState(() => _menu = true);
    WidgetsBinding.instance.addPostFrameCallback((_) => _menuFirst.requestFocus());
  }

  void _closeMenu() {
    if (!_menu) return;
    setState(() => _menu = false);
    try {
      Native.playCmd('resume');
    } catch (_) {}
    if (_running) PlatformBridge.setGameMode(true);
  }

  void _showToast(String t) {
    _toastTimer?.cancel();
    setState(() => _toast = t);
    _toastTimer = Timer(const Duration(seconds: 2), () {
      if (mounted) setState(() => _toast = null);
    });
  }

  void _cmd(String c, {bool close = true}) {
    try {
      final r = Native.playCmd(c, 1);
      if (r != 'ok') _showToast(r);
      if (close) _closeMenu();
    } catch (e) {
      _showToast('$e');
    }
  }

  Future<void> _exit() async {
    if (_leaving) return;
    _leaving = true;
    setState(() => _menu = false);
    _poll?.cancel();
    await PlatformBridge.setGameMode(false);
    try {
      Native.playCmd('stop'); // lưu trạng thái để lần sau "Chơi tiếp"
    } catch (_) {}
    await PlatformBridge.releaseSurface();
    if (mounted) Navigator.of(context).pop();
  }

  @override
  void dispose() {
    _poll?.cancel();
    _toastTimer?.cancel();
    _ticker?.dispose();
    _events?.cancel();
    _menuFirst.dispose();
    HardwareKeyboard.instance.removeHandler(_desktopKeys);
    if (!_leaving) {
      PlatformBridge.setGameMode(false);
      try {
        Native.playCmd('stop');
      } catch (_) {}
      PlatformBridge.releaseSurface();
    }
    _frame?.dispose();
    super.dispose();
  }

  // ---------------- giao diện ----------------
  Widget _screen(BoxConstraints c) {
    final s = _status;
    final aspect = (s != null && s.aspect > 0) ? s.aspect : 4 / 3;
    var w = c.maxWidth, h = c.maxWidth / aspect;
    if (h > c.maxHeight) {
      h = c.maxHeight;
      w = h * aspect;
    }
    if (_texture != null) {
      final dpr = MediaQuery.devicePixelRatioOf(context);
      final size = ((w * dpr).round(), (h * dpr).round());
      if (_surfaceSize != size && _running) {
        _surfaceSize = size;
        PlatformBridge.resizeSurface(size.$1, size.$2);
      }
      return SizedBox(width: w, height: h, child: Texture(textureId: _texture!, filterQuality: FilterQuality.none));
    }
    return SizedBox(
      width: w,
      height: h,
      child: _frame == null ? const SizedBox() : RawImage(image: _frame, fit: BoxFit.fill, filterQuality: FilterQuality.none),
    );
  }

  Widget _menuPanel() {
    Widget btn(String label, IconData icon, VoidCallback onTap, {FocusNode? node}) => Padding(
          padding: const EdgeInsets.only(bottom: 6),
          child: SizedBox(
            width: double.infinity,
            child: TextButton.icon(
              focusNode: node,
              style: TextButton.styleFrom(
                alignment: Alignment.centerLeft,
                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
                foregroundColor: Colors.white,
              ).copyWith(backgroundColor: WidgetStateProperty.resolveWith((st) => st.contains(WidgetState.focused) ? Colors.white : panel2),
                  foregroundColor: WidgetStateProperty.resolveWith((st) => st.contains(WidgetState.focused) ? Colors.black : Colors.white)),
              onPressed: onTap,
              icon: Icon(icon, size: 20),
              label: Text(label, style: const TextStyle(fontSize: 15)),
            ),
          ),
        );
    return Container(
      color: Colors.black54,
      alignment: Alignment.center,
      child: Container(
        width: 340,
        padding: const EdgeInsets.all(18),
        decoration: BoxDecoration(color: panel, borderRadius: BorderRadius.circular(14)),
        child: FocusScope(
          autofocus: true,
          child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [
            Text(widget.game.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w700)),
            Text('${widget.app.system(widget.game.system)?.name ?? ''}  ·  ${_status?.measuredFps.toStringAsFixed(0) ?? '-'} khung/giây',
                style: const TextStyle(fontSize: 11, color: textDim)),
            const SizedBox(height: 14),
            btn('Tiếp tục', Icons.play_arrow, _closeMenu, node: _menuFirst),
            btn('Lưu nhanh', Icons.save_alt, () => _cmd('save')),
            btn('Tải bản lưu nhanh', Icons.restore, () => _cmd('load')),
            btn('Chụp làm ảnh bìa', Icons.photo_camera_outlined, () => _cmd('poster')),
            btn('Chơi lại từ đầu', Icons.replay, () => _cmd('reset')),
            btn('Thoát (lưu để chơi tiếp)', Icons.logout, _exit),
          ]),
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final loading = !_running && _error == null;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) {
        if (didPop) return;
        if (_error != null || !_running) {
          _exit();
        } else if (_menu) {
          _closeMenu();
        } else {
          _openMenu();
        }
      },
      child: Scaffold(
        backgroundColor: Colors.black,
        body: Stack(fit: StackFit.expand, children: [
          Center(child: LayoutBuilder(builder: (ctx, c) => _screen(c))),
          if (loading)
            Center(
              child: Column(mainAxisSize: MainAxisSize.min, children: [
                const CircularProgressIndicator(),
                const SizedBox(height: 16),
                Text(widget.game.title, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w700)),
                const SizedBox(height: 6),
                Text(_status?.message.isNotEmpty == true ? _status!.message : 'Đang mở…', style: const TextStyle(color: textDim)),
              ]),
            ),
          if (_error != null)
            Center(
              child: Container(
                width: 560,
                padding: const EdgeInsets.all(22),
                decoration: BoxDecoration(color: panel, borderRadius: BorderRadius.circular(14)),
                child: Column(mainAxisSize: MainAxisSize.min, children: [
                  const Icon(Icons.error_outline, color: accent, size: 40),
                  const SizedBox(height: 10),
                  Text(_error!, textAlign: TextAlign.center),
                  const SizedBox(height: 16),
                  FilledButton(autofocus: true, onPressed: _exit, child: const Text('Về thư viện')),
                ]),
              ),
            ),
          if (_menu) _menuPanel(),
          if (_toast != null)
            Positioned(
              bottom: 30,
              left: 0,
              right: 0,
              child: Center(
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 9),
                  decoration: BoxDecoration(color: panel2, borderRadius: BorderRadius.circular(20)),
                  child: Text(_toast!),
                ),
              ),
            ),
          if (Platform.isLinux && _running && !_menu)
            const Positioned(
              right: 10,
              bottom: 8,
              child: Text('Esc: menu · mũi tên · Z/X · Enter', style: TextStyle(fontSize: 10, color: Colors.white38)),
            ),
        ]),
      ),
    );
  }
}
