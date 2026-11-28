import 'package:material_ui/material_ui.dart';

// ───────── Bảng màu NEON ─────────
// Nền gần đen hơi xanh để màu neon nổi; xanh lơ (cyan) là màu chủ đạo, hồng/tím neon làm điểm nhấn.
const brand = Color(0xFFD4FD52); // màu chủ đạo của app
const neonPink = Color(0xFFFF2BD6); // nhấn
const neonViolet = Color(0xFFA259FF);
const neonLime = Color(0xFF5CFF7A);
const neonMint = Color(0xFF00FFB2);
const neonBlue = Color(0xFF4D7CFF);
const neonYellow = Color(0xFFFFE600);
const neonOrange = Color(0xFFFF9E1B);

const accent = brand;
const bg = Color(0xFF14191A);
const panel = Color(0xFF1B2224);
const panel2 = Color(0xFF263033);
const textDim = Color(0xFF7D88A6);

/// Màu neon theo máy (thay cho màu trong lõi, vốn là màu "vật liệu").
const _systemNeon = <String, Color>{
  'nes': neonPink,
  'snes': neonViolet,
  'gb': neonLime,
  'gbc': neonMint,
  'gba': neonBlue,
  'md': Color(0xFF00E5FF),
  'sms': Color(0xFF28B8FF),
  'gg': neonYellow,
  'arcade': neonOrange,
};

Color systemNeon(String? id, [String? fallbackHex]) =>
    _systemNeon[id] ?? hexColor(fallbackHex, const Color(0xFF8A94B0));

Color hexColor(String? h, [Color fallback = const Color(0xFF424242)]) {
  if (h == null || h.length < 7) return fallback;
  return Color(int.parse(h.substring(1, 7), radix: 16) | 0xFF000000);
}

/// Vầng sáng neon quanh phần tử.
List<BoxShadow> neonGlow(Color c, {double blur = 18, double alpha = 0.55, double spread = 0}) =>
    [BoxShadow(color: c.withValues(alpha: alpha), blurRadius: blur, spreadRadius: spread)];

ThemeData buildTheme() {
  final base = ThemeData(brightness: Brightness.dark, colorSchemeSeed: brand, useMaterial3: true);
  final scheme = base.colorScheme.copyWith(
    primary: brand,
    onPrimary: Colors.black,
    secondary: neonPink,
    onSecondary: Colors.black,
    surface: panel,
    surfaceContainerHigh: panel2,
  );
  // Viền trắng sáng khi nút được chọn bằng remote/tay cầm.
  WidgetStateProperty<BorderSide?> focusSide(Color idle) => WidgetStateProperty.resolveWith((st) =>
      st.contains(WidgetState.focused) ? const BorderSide(color: Colors.white, width: 2.5) : BorderSide(color: idle, width: 1.2));
  final shape = WidgetStatePropertyAll<OutlinedBorder>(RoundedRectangleBorder(borderRadius: BorderRadius.circular(40)));
  return base.copyWith(
    scaffoldBackgroundColor: bg,
    colorScheme: scheme,
    focusColor: brand.withValues(alpha: 0.25),
    dialogTheme: DialogThemeData(
      backgroundColor: panel,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide(color: brand.withValues(alpha: 0.45), width: 1.2),
      ),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: ButtonStyle(
        backgroundColor: const WidgetStatePropertyAll(brand),
        foregroundColor: const WidgetStatePropertyAll(Colors.black),
        shape: shape,
        side: focusSide(Colors.transparent),
      ),
    ),
    // Nút viền: mặc định viền + chữ trắng; khi được chọn (focus) đổi sang màu chủ đạo.
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: ButtonStyle(
        foregroundColor: WidgetStateProperty.resolveWith((st) => st.contains(WidgetState.focused) ? brand : Colors.white),
        shape: shape,
        side: WidgetStateProperty.resolveWith((st) =>
            BorderSide(color: st.contains(WidgetState.focused) ? brand : Colors.white, width: st.contains(WidgetState.focused) ? 2.5 : 1.5)),
        overlayColor: WidgetStatePropertyAll(brand.withValues(alpha: 0.12)),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: ButtonStyle(
        foregroundColor: const WidgetStatePropertyAll(brand),
        shape: shape,
        side: focusSide(Colors.transparent),
      ),
    ),
    inputDecorationTheme: InputDecorationTheme(
      focusedBorder: const UnderlineInputBorder(borderSide: BorderSide(color: brand, width: 2)),
      prefixIconColor: brand,
    ),
    progressIndicatorTheme: const ProgressIndicatorThemeData(color: brand),
    dividerColor: Colors.white12,
  );
}
