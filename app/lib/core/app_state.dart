// Trạng thái app: khởi tạo lõi, nguồn ROM, quét, bộ lọc, danh sách game.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:path_provider/path_provider.dart';

import 'models.dart';
import 'native.dart';
import 'platform.dart';

class AppState extends ChangeNotifier {
  bool ready = false;
  String? error;
  String setupMessage = 'Đang khởi động…';
  List<SystemInfo> systems = [];
  Facets facets = Facets.empty();
  List<Game> games = [];
  List<Game> continueList = [];
  Filter filter = Filter();
  ScanStatus scan = ScanStatus.idle();
  bool storageAccess = true;
  List<String> sourceNames = [];
  Timer? _poll;
  int _gen = -1;

  SystemInfo? system(String? id) {
    for (final s in systems) {
      if (s.id == id) return s;
    }
    return null;
  }

  Future<void> init() async {
    try {
      final support = await getApplicationSupportDirectory();
      final cache = await getApplicationCacheDirectory();
      setupMessage = 'Đang chuẩn bị dữ liệu game…';
      notifyListeners();
      final meta = await _copyAsset('assets/metadata.sqlite', File('${support.path}/metadata.sqlite'));
      final bundled = await _copyBundledRoms(Directory('${support.path}/bundled_roms'));
      Native.init({
        'dataDir': '${support.path}/data',
        'cacheDir': cache.path,
        if (meta != null) 'metadata': meta.path,
        'posterAfterSecs': 15,
        'sources': [],
      });
      systems = Native.systems();
      await _applySources(bundled);
      ready = true;
      refresh();
      startScan();
      PlatformBridge.events.listen((e) {
        if (e == 'storage' || e == 'resume') {
          _applySources(bundled).then((_) => startScan());
        }
      });
    } catch (e) {
      error = '$e';
      notifyListeners();
    }
  }

  /// Chép file từ assets ra ổ (chỉ khi khác kích thước) để lõi Rust mở được bằng đường dẫn.
  Future<File?> _copyAsset(String asset, File dest) async {
    try {
      final data = await rootBundle.load(asset);
      if (!dest.existsSync() || dest.lengthSync() != data.lengthInBytes) {
        dest.parent.createSync(recursive: true);
        await dest.writeAsBytes(data.buffer.asUint8List(data.offsetInBytes, data.lengthInBytes), flush: true);
      }
      return dest;
    } catch (_) {
      return null;
    }
  }

  /// ROM đóng gói kèm app (assets/roms/...): chép ra bộ nhớ app một lần.
  Future<Directory?> _copyBundledRoms(Directory dir) async {
    try {
      final manifest = await AssetManifest.loadFromAssetBundle(rootBundle);
      final roms = manifest.listAssets().where((a) => a.startsWith('assets/roms/') && !a.endsWith('/.keep')).toList();
      if (roms.isEmpty) return null;
      var i = 0;
      for (final a in roms) {
        i++;
        setupMessage = 'Đang chép ROM có sẵn $i/${roms.length}…';
        notifyListeners();
        var rel = a.substring('assets/roms/'.length);
        try {
          rel = Uri.decodeComponent(rel); // khoá asset có thể bị mã hoá %20
        } catch (_) {}
        await _copyAsset(a, File('${dir.path}/$rel'));
      }
      return dir;
    } catch (_) {
      return null;
    }
  }

  Future<void> _applySources(Directory? bundled) async {
    final src = <Map<String, dynamic>>[];
    storageAccess = await PlatformBridge.hasStorageAccess();
    for (final r in await PlatformBridge.storageRoots()) {
      src.add({'kind': 'dir', 'id': r['id'], 'name': r['name'], 'path': r['path']});
    }
    if (bundled != null) src.add({'kind': 'dir', 'id': 'bundled', 'name': 'Có sẵn', 'path': bundled.path});
    // Máy tính (thử nghiệm): RETROKIT_ROMS=<thư mục>
    final dev = Platform.environment['RETROKIT_ROMS'];
    if (dev != null && dev.isNotEmpty) src.add({'kind': 'dir', 'id': 'dev', 'name': 'ROM', 'path': dev});
    // Cloud: assets/sources.json (sinh từ .env bằng tools/gen_sources.py)
    try {
      final js = jsonDecode(await rootBundle.loadString('assets/sources.json'));
      for (final s in js as List) {
        src.add(Map<String, dynamic>.from(s as Map));
      }
    } catch (_) {}
    sourceNames = [for (final s in src) '${s['name']}'];
    Native.setSources(src);
    notifyListeners();
  }

  void startScan() {
    if (!ready) return;
    Native.scanStart();
    _poll?.cancel();
    _poll = Timer.periodic(const Duration(milliseconds: 600), (_) {
      try {
        scan = Native.scanStatus();
      } catch (_) {
        return;
      }
      if (scan.generation != _gen && !scan.running) {
        _gen = scan.generation;
        refresh();
        _poll?.cancel();
      }
      notifyListeners();
    });
  }

  void refresh() {
    if (!ready) return;
    try {
      games = Native.query(filter.toJson());
      continueList = Native.query({'played': true, 'sort': 'recent', 'limit': 20});
      facets = Native.facets();
    } catch (e) {
      error = '$e';
    }
    notifyListeners();
  }

  void setFilter(void Function(Filter f) change) {
    change(filter);
    refresh();
  }

  void toggleFavorite(Game g) {
    Native.setFavorite(g.id, !g.favorite);
    refresh();
  }

  void setSystem(Game g, String? sys) {
    Native.setSystem(g.id, sys);
    refresh();
  }

  Game? reload(int id) {
    try {
      return Native.game(id);
    } catch (_) {
      return null;
    }
  }

  Future<void> requestStorage() async {
    await PlatformBridge.requestStorageAccess();
  }
}
