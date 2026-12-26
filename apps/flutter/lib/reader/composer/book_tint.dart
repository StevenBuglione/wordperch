import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/cover_size.dart';
import '../../ui/cover_colors.dart';
import '../../ui/cover_tint.dart';
import '../../ui/tones.dart';
import '../library_session.dart';

const _plain = (
  HSLColor.fromAHSL(1, 216, .72, .6),
  HSLColor.fromAHSL(1, 192, .6, .66),
);

CoverTint _tuned((HSLColor, HSLColor) pair, {required bool light}) {
  Color tune(HSLColor color, double shift) => color
      .withSaturation(color.saturation.clamp(.34, light ? .7 : .82))
      .withLightness(light ? .40 + shift : .60 + shift)
      .toColor();
  return CoverTint(tune(pair.$1, 0), tune(pair.$2, light ? .04 : .07), light);
}

class BookTint extends StatefulWidget {
  const BookTint(this.session, this.book, this.builder, {super.key});
  final LibrarySession session;
  final String? book;
  final Widget Function(BuildContext context, CoverTint colors) builder;

  @override
  State<BookTint> createState() => _BookTintState();
}

class _BookTintState extends State<BookTint> {
  static final _known = <String, (HSLColor, HSLColor)>{};
  late (HSLColor, HSLColor) colors = _known[widget.book] ?? _plain;
  int request = 0;

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  @override
  void didUpdateWidget(BookTint old) {
    super.didUpdateWidget(old);
    if (old.book != widget.book) unawaited(load());
  }

  Future<void> load() async {
    final current = ++request;
    final id = widget.book;
    final cover = id == null
        ? null
        : await widget.session.cover(id, CoverSize.tint);
    if (!mounted || current != request) return;
    if (cover == null) return setState(() => colors = _plain);
    final stream = cover.resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener((info, _) async {
      stream.removeListener(listener);
      final found = await CoverColors.resolve(cover, info.image);
      info.dispose();
      if (!mounted || current != request) return;
      final pair = found == null ? _plain : (found.primary, found.accent);
      _known[id!] = pair;
      setState(() => colors = pair);
    }, onError: (_, _) => stream.removeListener(listener));
    stream.addListener(listener);
  }

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<CoverTint?>(
    tween: _CoverTween(
      end: _tuned(colors, light: Tones.of(context) == Tones.paper),
    ),
    duration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 500),
    builder: (context, value, _) => widget.builder(context, value!),
  );
}

class _CoverTween extends Tween<CoverTint?> {
  _CoverTween({super.end});
  @override
  CoverTint? lerp(double t) => begin == null || end == null
      ? end ?? begin
      : CoverTint.lerp(begin!, end!, t);
}
