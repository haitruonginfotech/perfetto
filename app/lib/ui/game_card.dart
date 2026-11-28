import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../core/models.dart';
import 'labels.dart';
import 'theme.dart';
import 'tv_focus.dart';

/// Ảnh bìa game: poster tự chụp khi chơi, chưa có thì ô màu theo máy + tên game.
class Poster extends StatelessWidget {
  final Game game;
  final SystemInfo? system;
  final double fontScale;
  final bool showText; // false: chỉ vẽ nền, chữ do thẻ tự đặt
  const Poster({super.key, required this.game, this.system, this.fontScale = 1, this.showText = true});

  @override
  Widget build(BuildContext context) {
    final p = game.poster;
    if (p != null && File(p).existsSync()) {
      return Image.file(File(p), fit: BoxFit.cover, filterQuality: FilterQuality.none, gaplessPlayback: true,
          errorBuilder: (_, _, _) => _placeholder());
    }
    return _placeholder();
  }

  Widget _placeholder() {
    if (!showText) {
      final c = systemNeon(game.system, system?.color);
      return Container(decoration: BoxDecoration(gradient: RadialGradient(center: Alignment.topLeft, radius: 1.5, colors: [c.withValues(alpha: 0.55), Color.lerp(c, bg, 0.82)!, bg], stops: const [0, 0.55, 1])));
    }
    final c = systemNeon(game.system, system?.color);
    return Container(
      decoration: BoxDecoration(
        // nền tối, một vệt neon từ góc trên-trái
        gradient: RadialGradient(
          center: Alignment.topLeft,
          radius: 1.5,
          colors: [c.withValues(alpha: 0.55), Color.lerp(c, bg, 0.82)!, bg],
          stops: const [0, 0.55, 1],
        ),
      ),
      padding: EdgeInsets.all(8 * fontScale),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(system?.short ?? '?',
              style: TextStyle(fontSize: 11 * fontScale, fontWeight: FontWeight.w900, color: c, letterSpacing: 1.5, shadows: [Shadow(color: c, blurRadius: 8)])),
          const Spacer(),
          Text(game.title, maxLines: 3, overflow: TextOverflow.ellipsis,
              style: TextStyle(fontSize: 14 * fontScale, fontWeight: FontWeight.w700, height: 1.15, color: Colors.white)),
        ],
      ),
    );
  }
}

class GameCard extends StatelessWidget {
  final Game game;
  final SystemInfo? system;
  final VoidCallback onTap;
  final VoidCallback? onMenu;
  final bool autofocus;
  final FocusNode? focusNode;
  const GameCard({super.key, required this.game, this.system, required this.onTap, this.onMenu, this.autofocus = false, this.focusNode});

  @override
  Widget build(BuildContext context) {
    final sub = [
      system?.short ?? '?',
      if (game.players != null) playersLabel(game.players),
      if (game.variant != null) game.variant!,
    ].join(' · ');
    return TvFocus(
      autofocus: autofocus,
      focusNode: focusNode,
      onTap: onTap,
      onMenu: onMenu,
      glow: systemNeon(game.system, system?.color),
      radius: BorderRadius.circular(14),
      builder: (context, focused) => Container(
        decoration: BoxDecoration(color: focused ? panel2 : panel, borderRadius: BorderRadius.circular(12)),
        clipBehavior: Clip.antiAlias,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            AspectRatio(
              aspectRatio: 4 / 3,
              child: Stack(fit: StackFit.expand, children: [
                Poster(game: game, system: system),
                if (game.favorite) const Positioned(right: 5, top: 4, child: Icon(Icons.star_rounded, color: neonYellow, size: 18, shadows: [Shadow(color: neonYellow, blurRadius: 8)])),
                if (game.hasResume)
                  Positioned(
                    left: 5,
                    bottom: 5,
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
                      decoration: BoxDecoration(color: brand, borderRadius: BorderRadius.circular(4), boxShadow: neonGlow(brand, blur: 8)),
                      child: const Text('Chơi tiếp', style: TextStyle(fontSize: 9, fontWeight: FontWeight.w800, color: Colors.black)),
                    ),
                  ),
              ]),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(7, 5, 7, 6),
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(game.title, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w600)),
                const SizedBox(height: 2),
                Text(sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 10, color: textDim)),
              ]),
            ),
          ],
        ),
      ),
    );
  }
}

/// Thẻ poster dọc kiểu Netflix: chỉ có ảnh, tên game đè lên đáy ảnh. Dùng trong các hàng cuộn ngang và lưới.
class PosterCard extends StatelessWidget {
  final Game game;
  final SystemInfo? system;
  final VoidCallback onTap;
  final VoidCallback? onMenu;
  final bool autofocus;
  final FocusNode? focusNode;
  const PosterCard({super.key, required this.game, this.system, required this.onTap, this.onMenu, this.autofocus = false, this.focusNode});

  @override
  Widget build(BuildContext context) {
    final c = systemNeon(game.system, system?.color);
    return TvFocus(
      autofocus: autofocus,
      focusNode: focusNode,
      onTap: onTap,
      onMenu: onMenu,
      glow: brand,
      scale: 1.1,
      radius: BorderRadius.circular(8),
      builder: (context, focused) => ClipRRect(
        borderRadius: BorderRadius.circular(6),
        child: Stack(fit: StackFit.expand, children: [
          Poster(game: game, system: system, showText: false),
          // tối dần xuống đáy để chữ dễ đọc
          const DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(begin: Alignment.center, end: Alignment.bottomCenter, colors: [Colors.transparent, Color(0xDD000000)]),
            ),
          ),
          Positioned(
            left: 8,
            right: 8,
            bottom: 7,
            child: Text(game.title, maxLines: 2, overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontSize: 12, fontWeight: FontWeight.w700, height: 1.1, color: Colors.white, shadows: [Shadow(color: Colors.black, blurRadius: 4)])),
          ),
          Positioned(
            left: 0,
            top: 0,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(color: c, borderRadius: const BorderRadius.only(bottomRight: Radius.circular(6))),
              child: Text(system?.short ?? '?', style: const TextStyle(fontSize: 9, fontWeight: FontWeight.w900, color: Colors.black, letterSpacing: 0.8)),
            ),
          ),
          if (game.favorite) const Positioned(right: 5, top: 4, child: Icon(Icons.star_rounded, color: neonYellow, size: 18, shadows: [Shadow(color: Colors.black, blurRadius: 6)])),
          if (game.hasResume)
            const Positioned(left: 0, right: 0, bottom: 0, child: SizedBox(height: 4, child: ColoredBox(color: brand))),
        ]),
      ),
    );
  }
}
