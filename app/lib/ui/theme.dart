import 'package:material_ui/material_ui.dart';

const accent = Color(0xFFE53935);
const bg = Color(0xFF0B0D12);
const panel = Color(0xFF141821);
const panel2 = Color(0xFF1C212B);
const textDim = Color(0xFF8A94A6);

Color hexColor(String? h, [Color fallback = const Color(0xFF424242)]) {
  if (h == null || h.length < 7) return fallback;
  return Color(int.parse(h.substring(1, 7), radix: 16) | 0xFF000000);
}

ThemeData buildTheme() {
  final base = ThemeData(brightness: Brightness.dark, colorSchemeSeed: accent, useMaterial3: true);
  return base.copyWith(
    scaffoldBackgroundColor: bg,
    colorScheme: base.colorScheme.copyWith(primary: accent, surface: panel),
    focusColor: Colors.white24,
  );
}
