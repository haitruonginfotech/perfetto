// Màn hình thư viện: thanh lọc bên trái (máy, thể loại, số người chơi, yêu thích, lịch sử, tìm kiếm),
// lưới game bên phải, hàng "Chơi tiếp" ở đầu.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../core/app_state.dart';
import '../core/models.dart';
import '../core/platform.dart';
import 'game_card.dart';
import 'game_detail.dart';
import 'labels.dart';
import 'theme.dart';
import 'tv_focus.dart';

class LibraryScreen extends StatefulWidget {
  final AppState app;
  const LibraryScreen({super.key, required this.app});

  @override
  State<LibraryScreen> createState() => _LibraryScreenState();
}

class _LibraryScreenState extends State<LibraryScreen> {
  AppState get app => widget.app;
  final _gridFirst = FocusNode(debugLabel: 'grid-first');

  @override
  void dispose() {
    _gridFirst.dispose();
    super.dispose();
  }

  Future<void> _open(Game g) async {
    await showGameDetail(context, app, g);
    imageCache.clear(); // poster có thể vừa được chụp lại
    app.refresh();
  }

  Future<void> _search() async {
    final c = TextEditingController(text: app.filter.search ?? '');
    final q = await showDialog<String>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Tìm game'),
        content: SizedBox(
          width: 420,
          child: TextField(
            controller: c,
            autofocus: true,
            textInputAction: TextInputAction.search,
            decoration: const InputDecoration(hintText: 'Tên game…', prefixIcon: Icon(Icons.search)),
            onSubmitted: (v) => Navigator.pop(ctx, v),
          ),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, ''), child: const Text('Xoá tìm kiếm')),
          FilledButton(onPressed: () => Navigator.pop(ctx, c.text), child: const Text('Tìm')),
        ],
      ),
    );
    if (q != null) app.setFilter((f) => f.search = q.trim().isEmpty ? null : q.trim());
  }

  void _sort() async {
    final s = await showDialog<String>(
      context: context,
      builder: (ctx) => SimpleDialog(
        title: const Text('Sắp xếp'),
        children: [
          for (final e in sortLabels.entries)
            SimpleDialogOption(
              onPressed: () => Navigator.pop(ctx, e.key),
              child: Row(children: [
                Icon(app.filter.sort == e.key ? Icons.radio_button_checked : Icons.radio_button_off, size: 18),
                const SizedBox(width: 10),
                Text(e.value),
              ]),
            ),
        ],
      ),
    );
    if (s != null) app.setFilter((f) => f.sort = s);
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) async {
        if (didPop) return;
        if (!app.filter.isDefault) {
          app.setFilter((f) => f
            ..system = null
            ..genre = null
            ..players = null
            ..favorite = false
            ..played = false
            ..search = null);
          return;
        }
        final exit = await showDialog<bool>(
          context: context,
          builder: (ctx) => AlertDialog(
            title: const Text('Thoát RetroKit?'),
            actions: [
              TextButton(autofocus: true, onPressed: () => Navigator.pop(ctx, false), child: const Text('Ở lại')),
              FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Thoát')),
            ],
          ),
        );
        if (exit == true) {
          await PlatformBridge.exitApp();
          SystemNavigator.pop();
        }
      },
      child: Scaffold(
        body: AnimatedBuilder(
          animation: app,
          builder: (context, _) => Row(children: [
            SizedBox(width: 236, child: _sidebar()),
            Expanded(child: _main()),
          ]),
        ),
      ),
    );
  }

  // ---------------- thanh lọc ----------------
  Widget _sidebar() {
    final f = app.filter;
    final fc = app.facets;
    Widget item(String label, int? count, bool selected, VoidCallback onTap, {IconData? icon, Color? dot}) => Padding(
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 1.5),
          child: TvFocus(
            scale: 1.0,
            radius: BorderRadius.circular(8),
            onTap: onTap,
            builder: (ctx, focused) => Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 7),
              decoration: BoxDecoration(
                color: selected ? accent.withValues(alpha: 0.9) : (focused ? panel2 : Colors.transparent),
                borderRadius: BorderRadius.circular(8),
              ),
              child: Row(children: [
                if (icon != null) Icon(icon, size: 16, color: selected ? Colors.white : textDim),
                if (dot != null) Container(width: 9, height: 9, decoration: BoxDecoration(color: dot, shape: BoxShape.circle)),
                if (icon != null || dot != null) const SizedBox(width: 9),
                Expanded(child: Text(label, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13))),
                if (count != null) Text('$count', style: TextStyle(fontSize: 11, color: selected ? Colors.white70 : textDim)),
              ]),
            ),
          ),
        );
    Widget head(String t) => Padding(
          padding: const EdgeInsets.fromLTRB(20, 14, 20, 4),
          child: Text(t.toUpperCase(), style: const TextStyle(fontSize: 10, letterSpacing: 1.2, color: textDim, fontWeight: FontWeight.w700)),
        );
    return Container(
      color: panel,
      child: FocusTraversalGroup(
        child: ListView(
          padding: const EdgeInsets.symmetric(vertical: 14),
          children: [
            const Padding(
              padding: EdgeInsets.fromLTRB(20, 4, 20, 12),
              child: Text.rich(TextSpan(children: [
                TextSpan(text: 'Retro', style: TextStyle(fontSize: 24, fontWeight: FontWeight.w800)),
                TextSpan(text: 'Kit', style: TextStyle(fontSize: 24, fontWeight: FontWeight.w800, color: accent)),
              ])),
            ),
            item(f.search == null ? 'Tìm kiếm' : 'Tìm: “${f.search}”', null, f.search != null, _search, icon: Icons.search),
            item('Tất cả game', fc.total, f.isDefault, () => app.setFilter((x) => x
              ..system = null
              ..genre = null
              ..players = null
              ..favorite = false
              ..played = false
              ..search = null), icon: Icons.apps),
            item('Đã chơi', fc.played, f.played, () => app.setFilter((x) {
              x.played = !x.played;
              if (x.played) x.sort = 'recent';
            }), icon: Icons.history),
            item('Yêu thích', fc.favorites, f.favorite, () => app.setFilter((x) => x.favorite = !x.favorite), icon: Icons.star_rounded),
            head('Số người chơi'),
            item('1 người', fc.onePlayer, f.players == 1, () => app.setFilter((x) => x.players = x.players == 1 ? null : 1), icon: Icons.person),
            item('2 người trở lên', fc.twoPlayers, f.players == 2, () => app.setFilter((x) => x.players = x.players == 2 ? null : 2), icon: Icons.people),
            head('Máy'),
            for (final s in fc.systems)
              item(app.system(s.key)?.name ?? 'Chưa rõ máy', s.count, f.system == s.key,
                  () => app.setFilter((x) => x.system = x.system == s.key ? null : s.key), dot: hexColor(app.system(s.key)?.color)),
            head('Thể loại'),
            for (final g in fc.genres)
              item(genreLabel(g.key), g.count, f.genre == g.key, () => app.setFilter((x) => x.genre = x.genre == g.key ? null : g.key)),
            head('Thư viện'),
            item('Sắp xếp: ${sortLabels[f.sort]}', null, false, _sort, icon: Icons.sort),
            item(app.scan.running ? 'Đang quét…' : 'Quét lại ROM', null, false, app.startScan, icon: Icons.refresh),
            if (!app.storageAccess) item('Cấp quyền đọc USB', null, true, app.requestStorage, icon: Icons.usb),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 10, 16, 0),
              child: Text(
                app.scan.running ? app.scan.message : 'Nguồn: ${app.sourceNames.isEmpty ? 'chưa có' : app.sourceNames.join(', ')}',
                style: const TextStyle(fontSize: 10, color: textDim),
              ),
            ),
          ],
        ),
      ),
    );
  }

  // ---------------- lưới game ----------------
  String _viewTitle() {
    final f = app.filter;
    final parts = <String>[];
    if (f.played) parts.add('Đã chơi');
    if (f.favorite) parts.add('Yêu thích');
    if (f.system != null) parts.add(app.system(f.system)?.name ?? 'Chưa rõ máy');
    if (f.genre != null) parts.add(genreLabel(f.genre));
    if (f.players == 1) parts.add('1 người');
    if (f.players == 2) parts.add('2 người trở lên');
    if (f.search != null) parts.add('“${f.search}”');
    return parts.isEmpty ? 'Tất cả game' : parts.join(' · ');
  }

  Widget _main() {
    if (app.error != null && !app.ready) return Center(child: Text('Lỗi: ${app.error}'));
    if (!app.ready) {
      return Center(child: Column(mainAxisSize: MainAxisSize.min, children: [
        const CircularProgressIndicator(),
        const SizedBox(height: 14),
        Text(app.setupMessage),
      ]));
    }
    final games = app.games;
    final showContinue = app.filter.isDefault && app.continueList.isNotEmpty;
    return CustomScrollView(
      slivers: [
        SliverToBoxAdapter(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(22, 18, 22, 8),
            child: Row(children: [
              Expanded(child: Text(_viewTitle(), style: const TextStyle(fontSize: 20, fontWeight: FontWeight.w700), overflow: TextOverflow.ellipsis)),
              Text('${games.length} game · ${sortLabels[app.filter.sort]}', style: const TextStyle(color: textDim, fontSize: 12)),
            ]),
          ),
        ),
        if (showContinue) ...[
          const SliverToBoxAdapter(
            child: Padding(padding: EdgeInsets.fromLTRB(22, 4, 22, 6), child: Text('Chơi tiếp', style: TextStyle(fontSize: 14, fontWeight: FontWeight.w600))),
          ),
          SliverToBoxAdapter(
            child: SizedBox(
              height: 196,
              child: ListView.separated(
                scrollDirection: Axis.horizontal,
                padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 12),
                itemCount: app.continueList.length,
                separatorBuilder: (_, _) => const SizedBox(width: 12),
                itemBuilder: (ctx, i) {
                  final g = app.continueList[i];
                  return SizedBox(
                    width: 160,
                    child: GameCard(game: g, system: app.system(g.system), autofocus: i == 0, onTap: () => _open(g), onMenu: () => app.toggleFavorite(g)),
                  );
                },
              ),
            ),
          ),
          const SliverToBoxAdapter(child: SizedBox(height: 6)),
        ],
        if (games.isEmpty)
          SliverFillRemaining(
            hasScrollBody: false,
            child: Center(
              child: Text(
                app.scan.running
                    ? 'Đang quét ROM… ${app.scan.message}'
                    : (app.filter.isDefault
                        ? 'Chưa có game.\nCắm USB có ROM (thư mục nes, snes, gba, arcade…) rồi chọn “Quét lại ROM”.'
                        : 'Không có game nào khớp bộ lọc.'),
                textAlign: TextAlign.center,
                style: const TextStyle(color: textDim),
              ),
            ),
          )
        else
          SliverPadding(
            padding: const EdgeInsets.fromLTRB(22, 6, 22, 30),
            sliver: SliverGrid(
              gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
                maxCrossAxisExtent: 160, mainAxisSpacing: 14, crossAxisSpacing: 14, childAspectRatio: 0.92),
              delegate: SliverChildBuilderDelegate(
                (ctx, i) {
                  final g = games[i];
                  return GameCard(
                    game: g,
                    system: app.system(g.system),
                    autofocus: !showContinue && i == 0,
                    focusNode: i == 0 ? _gridFirst : null,
                    onTap: () => _open(g),
                    onMenu: () => app.toggleFavorite(g),
                  );
                },
                childCount: games.length,
              ),
            ),
          ),
      ],
    );
  }
}
