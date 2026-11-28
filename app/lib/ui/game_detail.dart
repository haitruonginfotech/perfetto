// Hộp chi tiết game: ảnh bìa, thông tin, nút Chơi tiếp / Chơi từ đầu / Yêu thích / Chọn máy.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../core/app_state.dart';
import '../core/models.dart';
import 'game_card.dart';
import 'labels.dart';
import 'player_screen.dart';
import 'theme.dart';

/// Mở hộp chi tiết; nếu người dùng chọn chơi thì mở màn chơi. Trả về khi đã quay lại thư viện.
Future<void> showGameDetail(BuildContext context, AppState app, Game game) async {
  final nav = Navigator.of(context);
  final resume = await showDialog<bool>(context: context, builder: (_) => _GameDetail(app: app, game: game));
  if (resume == null) return;
  final g = app.reload(game.id) ?? game;
  await nav.push(MaterialPageRoute(builder: (_) => PlayerScreen(app: app, game: g, resume: resume)));
}

class _GameDetail extends StatefulWidget {
  final AppState app;
  final Game game;
  const _GameDetail({required this.app, required this.game});

  @override
  State<_GameDetail> createState() => _GameDetailState();
}

class _GameDetailState extends State<_GameDetail> {
  late Game g = widget.game;

  void _play(bool resume) => Navigator.of(context).pop(resume);
  void _close() => Navigator.of(context).pop();

  Future<void> _pickSystem() async {
    final s = await showDialog<String>(
      context: context,
      builder: (ctx) => SimpleDialog(
        title: const Text('Game này của máy nào?'),
        children: [
          for (final s in widget.app.systems)
            SimpleDialogOption(onPressed: () => Navigator.pop(ctx, s.id), child: Text(s.name)),
        ],
      ),
    );
    if (s != null) {
      widget.app.setSystem(g, s);
      setState(() => g = widget.app.reload(g.id) ?? g);
    }
  }

  @override
  Widget build(BuildContext context) {
    final sys = widget.app.system(g.system);
    Widget row(String k, String? v) => v == null || v.isEmpty
        ? const SizedBox.shrink()
        : Padding(
            padding: const EdgeInsets.only(bottom: 4),
            child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
              SizedBox(width: 96, child: Text(k, style: const TextStyle(color: textDim, fontSize: 12))),
              Expanded(child: Text(v, style: const TextStyle(fontSize: 12))),
            ]),
          );
    return Shortcuts(
      // nút B của tay cầm (và Esc) = đóng hộp, quay lại danh sách
      shortcuts: const {
        SingleActivator(LogicalKeyboardKey.gameButtonB): DismissIntent(),
        SingleActivator(LogicalKeyboardKey.escape): DismissIntent(),
      },
      child: Actions(
        actions: {DismissIntent: CallbackAction<DismissIntent>(onInvoke: (_) {
          _close();
          return null;
        })},
        child: _dialog(sys, row),
      ),
    );
  }

  Widget _dialog(SystemInfo? sys, Widget Function(String, String?) row) {
    return Dialog(
      backgroundColor: panel,
      insetPadding: const EdgeInsets.symmetric(horizontal: 60, vertical: 40),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 760),
        child: Stack(children: [
        Padding(
          padding: const EdgeInsets.all(20),
          child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
            SizedBox(
              width: 300,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(10),
                child: AspectRatio(aspectRatio: 4 / 3, child: Poster(game: g, system: sys, fontScale: 1.6)),
              ),
            ),
            const SizedBox(width: 22),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
                Padding(padding: const EdgeInsets.only(right: 40), child: Text(g.title, style: const TextStyle(fontSize: 22, fontWeight: FontWeight.w800))),
                if (g.variant != null) Text(g.variant!, style: const TextStyle(color: textDim, fontSize: 12)),
                const SizedBox(height: 12),
                row('Máy', sys?.name ?? 'Chưa rõ'),
                row('Thể loại', g.genreKey == null ? null : '${genreLabel(g.genreKey)}${g.genre != null ? '  (${g.genre})' : ''}'),
                row('Người chơi', g.players == null ? null : (g.players! <= 1 ? '1 người' : 'tối đa ${g.players} người')),
                row('Năm', g.year),
                row('Hãng', g.developer),
                row('Đã chơi', g.playCount == 0 ? 'chưa' : '${g.playCount} lần · ${duration(g.playSeconds)} · ${ago(g.lastPlayed)}'),
                row('File', g.fileName),
                if (g.system == 'arcade' && g.bios != null) row('Cần BIOS', '${g.bios}.zip (đặt cùng thư mục)'),
                if (g.system == 'arcade' && g.parent != null) row('Bộ ROM gốc', '${g.parent}.zip (đặt cùng thư mục)'),
                const SizedBox(height: 16),
                Wrap(spacing: 10, runSpacing: 10, children: [
                  if (g.system == null)
                    FilledButton.icon(autofocus: true, onPressed: _pickSystem, icon: const Icon(Icons.help_outline), label: const Text('Chọn máy'))
                  else ...[
                    if (g.hasResume)
                      FilledButton.icon(autofocus: true, onPressed: () => _play(true), icon: const Icon(Icons.play_arrow), label: const Text('Chơi tiếp')),
                    (g.hasResume ? OutlinedButton.icon : FilledButton.icon)(
                      autofocus: !g.hasResume,
                      onPressed: () => _play(false),
                      icon: const Icon(Icons.replay),
                      label: Text(g.hasResume ? 'Chơi từ đầu' : 'Chơi'),
                    ),
                  ],
                  OutlinedButton.icon(
                    onPressed: () {
                      widget.app.toggleFavorite(g);
                      setState(() => g = widget.app.reload(g.id) ?? g);
                    },
                    icon: Icon(g.favorite ? Icons.star_rounded : Icons.star_border_rounded, color: g.favorite ? neonYellow : null),
                    label: Text(g.favorite ? 'Bỏ yêu thích' : 'Yêu thích'),
                  ),
                  if (g.system != null) TextButton(onPressed: _pickSystem, child: const Text('Đổi máy')),
                ]),
              ]),
            ),
          ]),
        ),
        // nút X đóng hộp
        Positioned(
          right: 6,
          top: 6,
          child: IconButton(
            tooltip: 'Đóng',
            onPressed: _close,
            icon: const Icon(Icons.close_rounded),
            style: ButtonStyle(
              foregroundColor: WidgetStateProperty.resolveWith((st) => st.contains(WidgetState.focused) ? brand : Colors.white),
              side: WidgetStateProperty.resolveWith((st) =>
                  BorderSide(color: st.contains(WidgetState.focused) ? brand : Colors.white54, width: st.contains(WidgetState.focused) ? 2.5 : 1.2)),
            ),
          ),
        ),
        ]),
      ),
    );
  }
}
