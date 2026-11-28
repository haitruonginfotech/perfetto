// Màn hình thư viện (giao diện neon): logo + hành động ở trên cùng, ngay dưới là các hàng bộ lọc
// (lọc nhanh / máy / thể loại) cuộn ngang, rồi các hàng poster kiểu Netflix (hoặc lưới khi đang lọc).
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
          _clearFilters();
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
        body: AnimatedBuilder(animation: app, builder: (context, _) => _main()),
      ),
    );
  }

  // ---------------- đầu trang: logo, hành động, bộ lọc ----------------
  /// Nút dạng viên thuốc, chọn được bằng remote/tay cầm. Đang chọn = tô đặc màu neon + vầng sáng.
  Widget _chip(String label, VoidCallback onTap,
      {int? count, bool selected = false, IconData? icon, Color color = brand, bool autofocus = false}) {
    return Padding(
      padding: const EdgeInsets.only(right: 9),
      child: TvFocus(
        autofocus: autofocus,
        scale: 1.06,
        glow: color,
        radius: BorderRadius.circular(40),
        onTap: onTap,
        builder: (ctx, focused) => AnimatedContainer(
          duration: const Duration(milliseconds: 140),
          padding: const EdgeInsets.symmetric(horizontal: 15, vertical: 8),
          decoration: BoxDecoration(
            color: selected ? color : (focused ? panel2 : panel),
            borderRadius: BorderRadius.circular(40),
            border: Border.all(color: selected ? color : color.withValues(alpha: 0.38), width: 1.1),
            boxShadow: selected ? neonGlow(color, blur: 14, alpha: 0.5) : null,
          ),
          child: Row(mainAxisSize: MainAxisSize.min, children: [
            if (icon != null) ...[Icon(icon, size: 16, color: selected ? Colors.black : color), const SizedBox(width: 7)],
            Text(label, style: TextStyle(fontSize: 13, fontWeight: FontWeight.w700, color: selected ? Colors.black : Colors.white)),
            if (count != null) ...[
              const SizedBox(width: 8),
              Text('$count', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: selected ? Colors.black54 : textDim)),
            ],
          ]),
        ),
      ),
    );
  }

  /// Một hàng bộ lọc cuộn ngang, có nhãn nhỏ bên trái.
  Widget _filterRow(String label, List<Widget> chips) {
    if (chips.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(left: 28),
      child: Row(children: [
        SizedBox(
          width: 70,
          child: Text(label, style: const TextStyle(fontSize: 10, letterSpacing: 1.5, fontWeight: FontWeight.w800, color: textDim)),
        ),
        Expanded(
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.fromLTRB(6, 9, 28, 9), // chừa chỗ cho vầng sáng
            child: Row(children: chips),
          ),
        ),
      ]),
    );
  }

  void _clearFilters() => app.setFilter((x) => x
    ..system = null
    ..genre = null
    ..players = null
    ..favorite = false
    ..played = false
    ..search = null);

  Widget _header() {
    final f = app.filter;
    return Padding(
      padding: const EdgeInsets.fromLTRB(28, 14, 20, 0),
      child: Row(children: [
        // Logo: hải cẩu cầm tay cầm + chữ RETROKIT (kiểu chữ đua xe, không nghiêng)
        Container(
          width: 64,
          height: 56,
          padding: const EdgeInsets.all(2),
          decoration: BoxDecoration(shape: BoxShape.rectangle, borderRadius: BorderRadius.circular(16)),
          child: Image.asset('assets/brand/seal.png', fit: BoxFit.contain, filterQuality: FilterQuality.medium),
        ),
        const SizedBox(width: 14),
        const Text.rich(TextSpan(children: [
          TextSpan(text: 'RETRO', style: TextStyle(fontFamily: 'RussoOne', fontSize: 32, letterSpacing: 3, color: Colors.white)),
          TextSpan(text: 'KIT', style: TextStyle(fontFamily: 'RussoOne', fontSize: 32, letterSpacing: 3, color: brand)),
        ])),
        const SizedBox(width: 22),
        Expanded(
          child: Text(
            app.scan.running ? 'Đang quét… ${app.scan.message}' : 'Nguồn: ${app.sourceNames.isEmpty ? 'chưa có' : app.sourceNames.join(' · ')}',
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontSize: 11, color: textDim),
          ),
        ),
        if (!app.storageAccess) _chip('Cấp quyền đọc USB', app.requestStorage, icon: Icons.usb, color: neonPink, selected: true),
        _chip(f.search == null ? 'Tìm kiếm' : 'Tìm: “${f.search}”', _search, icon: Icons.search, selected: f.search != null),
        _chip('Sắp xếp: ${sortLabels[f.sort]}', _sort, icon: Icons.swap_vert_rounded),
        _chip(app.scan.running ? 'Đang quét…' : 'Quét lại', app.startScan, icon: Icons.refresh_rounded),
      ]),
    );
  }

  Widget _filters() {
    final f = app.filter;
    final fc = app.facets;
    return FocusTraversalGroup(
      child: Column(children: [
        _filterRow('LỌC', [
          _chip('Tất cả', _clearFilters, count: fc.total, selected: f.isDefault, icon: Icons.apps_rounded, autofocus: f.isDefault),
          _chip('Đã chơi', () => app.setFilter((x) {
                x.played = !x.played;
                if (x.played) x.sort = 'recent';
              }), count: fc.played, selected: f.played, icon: Icons.history_rounded),
          _chip('Yêu thích', () => app.setFilter((x) => x.favorite = !x.favorite),
              count: fc.favorites, selected: f.favorite, icon: Icons.star_rounded, color: neonYellow),
          _chip('1 người', () => app.setFilter((x) => x.players = x.players == 1 ? null : 1),
              count: fc.onePlayer, selected: f.players == 1, icon: Icons.person_rounded, color: neonMint),
          _chip('2 người +', () => app.setFilter((x) => x.players = x.players == 2 ? null : 2),
              count: fc.twoPlayers, selected: f.players == 2, icon: Icons.people_alt_rounded, color: neonMint),
        ]),
        _filterRow('MÁY', [
          for (final s in fc.systems)
            _chip(app.system(s.key)?.name ?? 'Chưa rõ máy', () => app.setFilter((x) => x.system = x.system == s.key ? null : s.key),
                count: s.count, selected: f.system == s.key, color: systemNeon(s.key, app.system(s.key)?.color)),
        ]),
        _filterRow('THỂ LOẠI', [
          for (final g in fc.genres)
            _chip(genreLabel(g.key), () => app.setFilter((x) => x.genre = x.genre == g.key ? null : g.key),
                count: g.count, selected: f.genre == g.key, color: neonViolet),
        ]),
      ]),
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
    final browse = app.filter.isDefault; // chưa lọc → kiểu Netflix: nhiều hàng theo chủ đề
    final rows = browse ? _buildRows(games) : const <_RowData>[];
    return CustomScrollView(
      slivers: [
        SliverToBoxAdapter(child: _header()),
        SliverToBoxAdapter(child: _filters()),
        if (!browse)
          SliverToBoxAdapter(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(28, 6, 28, 6),
              child: Row(children: [
                Expanded(child: Text(_viewTitle(), style: const TextStyle(fontSize: 19, fontWeight: FontWeight.w800), overflow: TextOverflow.ellipsis)),
                Text('${games.length} game', style: const TextStyle(color: brand, fontSize: 12, fontWeight: FontWeight.w700)),
              ]),
            ),
          ),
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
        else if (browse)
          SliverList(
            delegate: SliverChildBuilderDelegate(
              (ctx, i) => _row(rows[i], first: i == 0),
              childCount: rows.length,
            ),
          )
        else
          SliverPadding(
            padding: const EdgeInsets.fromLTRB(28, 8, 28, 30),
            sliver: SliverGrid(
              gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
                maxCrossAxisExtent: 160, mainAxisSpacing: 14, crossAxisSpacing: 14, childAspectRatio: 2 / 3),
              delegate: SliverChildBuilderDelegate(
                (ctx, i) {
                  final g = games[i];
                  return PosterCard(
                    game: g,
                    system: app.system(g.system),
                    autofocus: i == 0,
                    focusNode: i == 0 ? _gridFirst : null,
                    onTap: () => _open(g),
                    onMenu: () => app.toggleFavorite(g),
                  );
                },
                childCount: games.length,
              ),
            ),
          ),
        const SliverToBoxAdapter(child: SizedBox(height: 30)),
      ],
    );
  }

  /// Các hàng của màn hình chính: Chơi tiếp, Yêu thích, rồi theo máy và theo thể loại.
  List<_RowData> _buildRows(List<Game> games) {
    // game có poster thật lên trước để hàng đẹp hơn (giữ nguyên thứ tự sắp xếp trong từng nhóm)
    List<Game> pick(Iterable<Game> it) {
      final l = it.toList();
      final withArt = l.where((g) => g.poster != null).toList();
      final without = l.where((g) => g.poster == null).toList();
      return [...withArt, ...without].take(40).toList();
    }

    final rows = <_RowData>[];
    if (app.continueList.isNotEmpty) rows.add(_RowData('Chơi tiếp', app.continueList));
    final fav = games.where((g) => g.favorite).toList();
    if (fav.isNotEmpty) rows.add(_RowData('Yêu thích của bạn', pick(fav)));
    final two = games.where((g) => (g.players ?? 0) >= 2).toList();
    if (two.isNotEmpty) rows.add(_RowData('Chơi cùng bạn bè (2 người +)', pick(two)));
    for (final s in app.facets.systems) {
      final l = games.where((g) => g.system == s.key).toList();
      if (l.isNotEmpty) rows.add(_RowData(app.system(s.key)?.name ?? 'Chưa rõ máy', pick(l)));
    }
    for (final g in app.facets.genres) {
      final l = games.where((x) => x.genreKey == g.key || x.genre == g.key).toList();
      if (l.length >= 3) rows.add(_RowData(genreLabel(g.key), pick(l)));
    }
    return rows;
  }

  Widget _row(_RowData r, {bool first = false}) {
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Padding(
        padding: const EdgeInsets.fromLTRB(28, 14, 28, 0),
        child: Text(r.title, style: const TextStyle(fontSize: 20, fontWeight: FontWeight.w700, color: Colors.white)),
      ),
      SizedBox(
        height: 262,
        child: ListView.separated(
          scrollDirection: Axis.horizontal,
          clipBehavior: Clip.none,
          padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 18),
          itemCount: r.games.length,
          separatorBuilder: (_, _) => const SizedBox(width: 8),
          itemBuilder: (ctx, i) {
            final g = r.games[i];
            return SizedBox(
              width: 150,
              child: PosterCard(
                game: g,
                system: app.system(g.system),
                autofocus: false,
                onTap: () => _open(g),
                onMenu: () => app.toggleFavorite(g),
              ),
            );
          },
        ),
      ),
    ]);
  }
}

class _RowData {
  final String title;
  final List<Game> games;
  _RowData(this.title, this.games);
}
