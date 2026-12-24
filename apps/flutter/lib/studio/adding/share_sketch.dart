import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';

class ShareSketch extends StatelessWidget {
  const ShareSketch({this.icon, this.choose, this.pressed = false, super.key});
  final ui.Image? icon;
  final VoidCallback? choose;
  final bool pressed;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final paper = tones == Tones.paper;
    return Material(
      color: paper ? const Color(0xffd9d5cd) : Colors.black,
      child: Stack(
        fit: StackFit.expand,
        children: [
          Positioned(top: 96, left: 28, right: 28, child: _Mail(tones)),
          Positioned.fill(
            child: ColoredBox(
              color: Colors.black.withValues(alpha: paper ? .18 : .4),
            ),
          ),
          Align(alignment: Alignment.bottomCenter, child: _sheet(tones)),
        ],
      ),
    );
  }

  Widget _sheet(Tones tones) => Container(
    height: 372,
    margin: const EdgeInsets.all(8),
    decoration: ShapeDecoration(
      color: tones == Tones.paper ? const Color(0xfffbf9f5) : tones.raised,
      shape: const RoundedSuperellipseBorder(
        borderRadius: BorderRadius.all(Radius.circular(30)),
      ),
    ),
    padding: const EdgeInsets.fromLTRB(22, 20, 0, 24),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          spacing: 12,
          children: [
            Container(
              width: 44,
              height: 56,
              decoration: BoxDecoration(
                color: tones.ink.withValues(alpha: .1),
                borderRadius: BorderRadius.circular(5),
              ),
              child: WpGlyph(
                Icons.article_outlined,
                size: 22,
                color: tones.secondary,
              ),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(
                    'linden_harbour4_FINAL',
                    17,
                    weight: FontWeight.w600,
                    tracking: -.35,
                    lines: 1,
                  ),
                  text('EPUB, 2.4 MB', 15, color: tones.secondary),
                ],
              ),
            ),
          ],
        ),
        gap(26),
        SizedBox(
          height: 96,
          child: ListView(
            scrollDirection: Axis.horizontal,
            children: [
              _app(tones, 'WordPerch', icon: icon, run: choose),
              for (var i = 0; i < 5; i++) _app(tones, ''),
            ],
          ),
        ),
        gap(22),
        for (final width in [150.0, 116.0])
          Container(
            height: 48,
            margin: const EdgeInsets.only(right: 22, bottom: 8),
            padding: const EdgeInsets.symmetric(horizontal: 16),
            alignment: Alignment.centerLeft,
            decoration: BoxDecoration(
              color: tones.ink.withValues(alpha: .06),
              borderRadius: BorderRadius.circular(16),
            ),
            child: _Words(tones, width),
          ),
      ],
    ),
  );

  Widget _app(Tones tones, String name, {ui.Image? icon, VoidCallback? run}) {
    final face = ClipRSuperellipse(
      borderRadius: BorderRadius.circular(16),
      child: SizedBox.square(
        dimension: 64,
        child: icon == null
            ? ColoredBox(color: tones.ink.withValues(alpha: .08))
            : RawImage(image: icon, fit: BoxFit.cover),
      ),
    );
    final tile = AnimatedScale(
      scale: pressed && run != null ? .9 : 1,
      duration: const Duration(milliseconds: 140),
      child: Column(
        children: [
          face,
          gap(7),
          name.isEmpty ? _Words(tones, 38) : text(name, 12),
        ],
      ),
    );
    return Padding(
      padding: const EdgeInsets.only(right: 18),
      child: run == null ? tile : Press(name, run, tile, radius: 16),
    );
  }
}

class _Words extends StatelessWidget {
  const _Words(this.tones, this.width);
  final Tones tones;
  final double width;

  @override
  Widget build(BuildContext context) => Container(
    width: width,
    height: 9,
    decoration: BoxDecoration(
      color: tones.ink.withValues(alpha: .13),
      borderRadius: BorderRadius.circular(5),
    ),
  );
}

class _Mail extends StatelessWidget {
  const _Mail(this.tones);
  final Tones tones;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 18,
    children: [
      for (final width in [210.0, 330.0, 300.0, 316.0, 180.0])
        _Words(tones, width),
      Container(
        height: 74,
        decoration: BoxDecoration(
          color: tones.ink.withValues(alpha: .1),
          borderRadius: BorderRadius.circular(16),
        ),
      ),
    ],
  );
}
