// RetroKit: chơi game cổ điển trên Android TV / điện thoại / iOS.
// Giao diện Flutter; lõi Rust (libretrokit) chạy core libretro, quản lý thư viện ROM.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'core/app_state.dart';
import 'ui/library_screen.dart';
import 'ui/theme.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  SystemChrome.setEnabledSystemUIMode(SystemUiMode.immersiveSticky);
  final app = AppState();
  runApp(RetroKitApp(app: app));
  app.init();
}

class RetroKitApp extends StatelessWidget {
  final AppState app;
  const RetroKitApp({super.key, required this.app});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'RetroKit',
      debugShowCheckedModeBanner: false,
      theme: buildTheme(),
      darkTheme: buildTheme(),
      themeMode: ThemeMode.dark,
      // Remote Android TV: nút OK (select) và nút A tay cầm = bấm
      shortcuts: {
        ...WidgetsApp.defaultShortcuts,
        const SingleActivator(LogicalKeyboardKey.select): const ActivateIntent(),
        const SingleActivator(LogicalKeyboardKey.gameButtonA): const ActivateIntent(),
      },
      home: LibraryScreen(app: app),
    );
  }
}
