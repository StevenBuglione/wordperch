import 'dart:math' as math;
import 'dart:ui';

class PrintCamera {
  const PrintCamera({
    required this.screen,
    required this.pages,
    required this.zoom,
    this.rtl = false,
    this.page = 0,
    this.across = 0,
    this.down = 0,
  });

  PrintCamera.opening({
    required this.screen,
    required this.pages,
    required this.zoom,
    this.rtl = false,
    bool atEnd = false,
  }) : page = atEnd ? pages.length - 1 : 0,
       across = atEnd == rtl ? 0 : 1,
       down = atEnd ? 1 : 0;

  final Size screen;
  final List<Size> pages;
  final double zoom, across, down;
  final bool rtl;
  final int page;

  static const steps = [1.0, 1.6, 2.4];
  static const _share = .55;

  static double after(double zoom) =>
      steps.where((step) => step > zoom + .01).firstOrNull ?? steps.first;

  static List<Size> fit(List<double> ratios, Size room) {
    final wide = ratios.fold(0.0, (sum, ratio) => sum + ratio);
    final height = math.min(room.height, room.width / wide);
    return [for (final ratio in ratios) Size(height * ratio, height)];
  }

  Size get _page => pages[page] * zoom;
  double get _besideRoom => math.max(0, _page.width - screen.width);
  double get _belowRoom => math.max(0, _page.height - screen.height);

  Offset get origin {
    if (zoom <= 1) {
      final wide = pages.fold(0.0, (sum, size) => sum + size.width);
      return Offset(
        (screen.width - wide) / 2,
        (screen.height - pages.first.height) / 2,
      );
    }
    var before = 0.0;
    for (var i = 0; i < pages.length; i++) {
      if (rtl ? i > page : i < page) before += pages[i].width * zoom;
    }
    final left = _besideRoom > 0
        ? -across * _besideRoom
        : (screen.width - _page.width) / 2;
    final top = _belowRoom > 0
        ? -down * _belowRoom
        : (screen.height - _page.height) / 2;
    return Offset(left - before, top);
  }

  PrintCamera _at({int? page, double? across, double? down}) => PrintCamera(
    screen: screen,
    pages: pages,
    zoom: zoom,
    rtl: rtl,
    page: page ?? this.page,
    across: across ?? this.across,
    down: down ?? this.down,
  );

  double get _start => rtl ? 1 : 0;

  PrintCamera? sideways(int sign) {
    final room = _besideRoom;
    final next = room == 0
        ? across
        : (across + sign * screen.width * _share / room).clamp(0.0, 1.0);
    if (room > 0 && (next - across).abs() > .001) return _at(across: next);
    final other = page + (rtl ? -sign : sign);
    if (other < 0 || other >= pages.length) return null;
    return _at(page: other, across: sign > 0 ? 0 : 1);
  }

  PrintCamera? vertically(int sign) {
    final room = _belowRoom;
    final next = room == 0
        ? down
        : (down + sign * screen.height * _share / room).clamp(0.0, 1.0);
    if (room > 0 && (next - down).abs() > .001) return _at(down: next);
    final other = page + sign;
    if (other < 0 || other >= pages.length) return null;
    return _at(
      page: other,
      down: sign > 0 ? 0 : 1,
      across: sign > 0 ? _start : 1 - _start,
    );
  }
}
