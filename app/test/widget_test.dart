import 'package:flutter_test/flutter_test.dart';
import 'package:retrokit/core/models.dart';
import 'package:retrokit/ui/labels.dart';

void main() {
  test('bộ lọc ra JSON', () {
    final f = Filter()
      ..system = 'nes'
      ..players = 2
      ..favorite = true;
    final j = f.toJson();
    expect(j['system'], 'nes');
    expect(j['players'], 2);
    expect(j['favorite'], true);
    expect(f.isDefault, false);
  });

  test('nhãn', () {
    expect(genreLabel('beatemup'), 'Đánh theo màn');
    expect(duration(3725), '1 giờ 2 phút');
  });
}
