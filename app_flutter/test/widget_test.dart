import 'package:flutter_test/flutter_test.dart';
import 'package:rawtorrent_app/music/apple_theme.dart';

void main() {
  test('formats sizes and times cleanly', () {
    expect(fmtSize(0), '0 B');
    expect(fmtSize(2048), '2 KB');
    expect(fmtSize(4 * 1024 * 1024), '4.0 MB');
    expect(fmtElapsed(83), '01:23');
    expect(fmtElapsed(3840), '1h 04m');
    expect(fmtEta(45, finished: false, paused: false), '45s left');
    expect(fmtEta(100, finished: true, paused: false), 'Done');
    expect(fmtTimeLeft(100, 100, 10, true, false), 'Done');
    expect(fmtTimeLeft(100, 20, 10, false, true), 'Paused');
    expect(fmtTimeLeft(100 * 1024 * 1024, 0, 10.0, false, false), '10s left');
  });

  test('produces deterministic artwork gradients', () {
    expect(artworkGradientFor('debian.iso'), artworkGradientFor('debian.iso'));
    expect(artworkGradientFor('debian.iso').length, 3);
  });
}
