// Dữ liệu trả về từ lõi Rust (JSON).

class SystemInfo {
  final String id, name, short, core, color;
  SystemInfo.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        name = j['name'],
        short = j['short'],
        core = j['core'],
        color = j['color'];
}

class Game {
  final int id;
  final String path, source, fileName, title;
  final String? system, genre, genreKey, year, developer, poster, variant, parent, bios;
  final int? players;
  final bool favorite, hasResume;
  final int? lastPlayed;
  final int playCount, playSeconds, size;

  Game.fromJson(Map<String, dynamic> j)
      : id = j['id'],
        path = j['path'],
        source = j['source'] ?? '',
        fileName = j['fileName'] ?? '',
        title = j['title'] ?? '',
        system = j['system'],
        genre = j['genre'],
        genreKey = j['genreKey'],
        year = j['year'],
        developer = j['developer'],
        poster = j['poster'],
        variant = j['variant'],
        parent = j['parent'],
        bios = j['bios'],
        players = j['players'],
        favorite = j['favorite'] == true,
        hasResume = j['hasResume'] == true,
        lastPlayed = j['lastPlayed'],
        playCount = j['playCount'] ?? 0,
        playSeconds = j['playSeconds'] ?? 0,
        size = j['size'] ?? 0;
}

class Facet {
  final String key;
  final int count;
  Facet(this.key, this.count);
}

class Facets {
  final int total, favorites, played, onePlayer, twoPlayers;
  final List<Facet> systems, genres;
  Facets.empty()
      : total = 0,
        favorites = 0,
        played = 0,
        onePlayer = 0,
        twoPlayers = 0,
        systems = const [],
        genres = const [];
  Facets.fromJson(Map<String, dynamic> j)
      : total = j['total'] ?? 0,
        favorites = j['favorites'] ?? 0,
        played = j['played'] ?? 0,
        onePlayer = j['players']?['one'] ?? 0,
        twoPlayers = j['players']?['two'] ?? 0,
        systems = [for (final f in (j['systems'] as List? ?? [])) Facet(f['key'], f['count'])],
        genres = [for (final f in (j['genres'] as List? ?? [])) Facet(f['key'], f['count'])];
}

/// Bộ lọc thư viện (gửi sang Rust dạng JSON).
class Filter {
  String? system, genre, search;
  int? players; // 1 = một người, 2 = hai người trở lên
  bool favorite = false, played = false;
  String sort = 'title'; // title | recent | played | year | added

  Filter copy() => Filter()
    ..system = system
    ..genre = genre
    ..search = search
    ..players = players
    ..favorite = favorite
    ..played = played
    ..sort = sort;

  bool get isDefault => system == null && genre == null && (search ?? '').isEmpty && players == null && !favorite && !played;

  Map<String, dynamic> toJson() => {
        if (system != null) 'system': system,
        if (genre != null) 'genre': genre,
        if ((search ?? '').isNotEmpty) 'search': search,
        if (players != null) 'players': players,
        'favorite': favorite,
        'played': played,
        'sort': sort,
        'limit': 5000,
      };
}

class ScanStatus {
  final bool running;
  final String message;
  final int generation;
  final Map<String, dynamic>? report;
  ScanStatus.fromJson(Map<String, dynamic> j)
      : running = j['running'] == true,
        message = j['message'] ?? '',
        generation = j['generation'] ?? 0,
        report = j['report'];
  ScanStatus.idle()
      : running = false,
        message = '',
        generation = 0,
        report = null;
}

class PlayStatus {
  final String state, message, coreName;
  final int width, height;
  final double aspect, fps, measuredFps;
  PlayStatus.fromJson(Map<String, dynamic> j)
      : state = j['state'] ?? '',
        message = j['message'] ?? '',
        coreName = j['coreName'] ?? '',
        width = j['width'] ?? 0,
        height = j['height'] ?? 0,
        aspect = (j['aspect'] ?? 0).toDouble(),
        fps = (j['fps'] ?? 0).toDouble(),
        measuredFps = (j['measuredFps'] ?? 0).toDouble();
}
