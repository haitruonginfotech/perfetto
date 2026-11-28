// Nhãn tiếng Việt cho thể loại, sắp xếp...

const genreLabels = <String, String>{
  'platform': 'Đi cảnh',
  'action': 'Hành động',
  'shooter': 'Bắn súng',
  'fighting': 'Đối kháng',
  'beatemup': 'Đánh theo màn',
  'sports': 'Thể thao',
  'racing': 'Đua xe',
  'puzzle': 'Giải đố',
  'rpg': 'Nhập vai',
  'adventure': 'Phiêu lưu',
  'strategy': 'Chiến thuật',
  'board': 'Trí tuệ / Bài',
  'other': 'Khác',
};

String genreLabel(String? k) => genreLabels[k] ?? (k ?? 'Chưa rõ');

const sortLabels = <String, String>{
  'title': 'Tên A-Z',
  'recent': 'Mới chơi',
  'played': 'Chơi nhiều',
  'year': 'Năm phát hành',
  'added': 'Mới thêm',
};

String playersLabel(int? n) => n == null ? '' : (n <= 1 ? '1 người' : '$n người');

String duration(int seconds) {
  if (seconds < 60) return '$seconds giây';
  final m = seconds ~/ 60;
  if (m < 60) return '$m phút';
  return '${m ~/ 60} giờ ${m % 60} phút';
}

String ago(int? unix) {
  if (unix == null) return '';
  final d = DateTime.now().difference(DateTime.fromMillisecondsSinceEpoch(unix * 1000));
  if (d.inMinutes < 1) return 'vừa xong';
  if (d.inHours < 1) return '${d.inMinutes} phút trước';
  if (d.inDays < 1) return '${d.inHours} giờ trước';
  if (d.inDays < 30) return '${d.inDays} ngày trước';
  return '${(d.inDays / 30).floor()} tháng trước';
}
