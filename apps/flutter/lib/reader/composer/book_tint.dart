import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/cover_colors.dart';
import '../../ui/leaves.dart';
import '../../ui/tones.dart';
import '../library_session.dart';

const _plain = (
  HSLColor.fromAHSL(1, 216, .72, .6),
  HSLColor.fromAHSL(1, 192, .6, .66),
);

LeafColors _tuned((HSLColor, HSLColor) pair, {required bool light}) {
  Color tune(HSLColor color, double shift) => color
      .withSaturation(color.saturation.clamp(.34, light ? .7 : .82))
      .withLightness(light ? .40 + shift : .60 + shift)
      .toColor();
  return LeafColors(tune(pair.$1, 0), tune(pair.$2, light ? .04 : .07), light);
}

extension LeafSurface on LeafColors {
  LeafColors get filled {
    Color deep(Color color, double lightness) =>
        HSLColor.fromColor(color).withLightness(lightness).toColor();
    return LeafColors(deep(start, .33), deep(end, .43), light);
  }
}

class BookTint extends StatefulWidget {
  const BookTint(this.session, this.book, this.builder, {super.key});
  final LibrarySession session;
  final String? book;
  final Widget Function(BuildContext context, LeafColors colors) builder;

  @override
  State<BookTint> createState() => _BookTintState();
}

class _BookTintState extends State<BookTint> {
  (HSLColor, HSLColor) colors = _plain;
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
    final cover = id == null ? null : await widget.session.cover(id);
    if (!mounted || current != request) return;
    if (cover == null) return setState(() => colors = _plain);
    final stream = cover.resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener((info, _) async {
      stream.removeListener(listener);
      final found = await CoverColors.resolve(cover, info.image);
      info.dispose();
      if (!mounted || current != request) return;
      setState(
        () => colors = found == null ? _plain : (found.primary, found.accent),
      );
    }, onError: (_, _) => stream.removeListener(listener));
    stream.addListener(listener);
  }

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<LeafColors?>(
    tween: _LeafTween(
      end: _tuned(colors, light: Tones.of(context) == Tones.paper),
    ),
    duration: MediaQuery.disableAnimationsOf(context)
        ? Duration.zero
        : const Duration(milliseconds: 500),
    builder: (context, value, _) => widget.builder(context, value!),
  );
}

class _LeafTween extends Tween<LeafColors?> {
  _LeafTween({super.end});
  @override
  LeafColors? lerp(double t) => begin == null || end == null
      ? end ?? begin
      : LeafColors.lerp(begin!, end!, t);
}
