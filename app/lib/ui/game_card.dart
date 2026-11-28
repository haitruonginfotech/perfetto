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
  const Poster({super.key, required this.game, this.system, this.fontScale = 1});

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
    final c = hexColor(system?.color);
    return Container(
      decoration: BoxDecoration(
        gradient: LinearGradient(colors: [c, Color.lerp(c, Colors.black, 0.55)!], begin: Alignment.topLeft, end: Alignment.bottomRight),
      ),
      padding: EdgeInsets.all(8 * fontScale),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(system?.short ?? '?', style: TextStyle(fontSize: 11 * fontScale, fontWeight: FontWeight.w800, color: Colors.white70, letterSpacing: 1)),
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
      builder: (context, focused) => Container(
        decoration: BoxDecoration(color: focused ? panel2 : panel, borderRadius: BorderRadius.circular(10)),
        clipBehavior: Clip.antiAlias,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            AspectRatio(
              aspectRatio: 4 / 3,
              child: Stack(fit: StackFit.expand, children: [
                Poster(game: game, system: system),
                if (game.favorite) const Positioned(right: 5, top: 4, child: Icon(Icons.star_rounded, color: Color(0xFFFFC107), size: 18)),
                if (game.hasResume)
                  Positioned(
                    left: 5,
                    bottom: 5,
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
                      decoration: BoxDecoration(color: accent, borderRadius: BorderRadius.circular(4)),
                      child: const Text('Chơi tiếp', style: TextStyle(fontSize: 9, fontWeight: FontWeight.w700)),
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
