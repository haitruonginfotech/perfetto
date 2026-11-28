// Kênh tới Kotlin / Swift: USB, quyền, Surface vẽ game, chế độ chơi (phím tay cầm đi thẳng vào lõi).
import 'dart:async';

import 'package:flutter/services.dart';

class PlatformBridge {
  static const _m = MethodChannel('retrokit/platform');
  static const _e = EventChannel('retrokit/events');
  static Stream<String>? _events;

  /// Sự kiện: menu (Back khi chơi), storage (cắm/rút USB), pause, resume.
  static Stream<String> get events => _events ??= _e
      .receiveBroadcastStream()
      .map((e) => (e is Map ? e['type'] : e).toString())
      .handleError((_) {})
      .asBroadcastStream();

  static Future<T?> _call<T>(String m, [Map<String, dynamic>? a]) async {
    try {
      return await _m.invokeMethod<T>(m, a);
    } on MissingPluginException {
      return null;
    } on PlatformException {
      return null;
    }
  }

  static Future<List<Map<String, dynamic>>> storageRoots() async {
    final r = await _call<List>('storageRoots');
    return [for (final x in r ?? const []) Map<String, dynamic>.from(x as Map)];
  }

  static Future<bool> hasStorageAccess() async => await _call<bool>('hasStorageAccess') ?? true;
  static Future<void> requestStorageAccess() => _call('requestStorageAccess');

  /// id texture Flutter, hoặc null nếu nền tảng không có (dùng khung hình phần mềm).
  static Future<int?> createSurface(int w, int h) => _call<int>('createSurface', {'width': w, 'height': h});
  static Future<void> resizeSurface(int w, int h) => _call('resizeSurface', {'width': w, 'height': h});
  static Future<void> releaseSurface() => _call('releaseSurface');
  static Future<void> setGameMode(bool on) => _call('setGameMode', {'on': on});
  static Future<void> exitApp() => _call('exit');
}
