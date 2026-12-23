import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../typography.dart';
import 'jacket.dart';
import 'shell.dart';

class StoryPage extends StatelessWidget {
  const StoryPage({
    required this.children,
    this.dock = const [],
    this.cover,
    super.key,
  });
  final List<Widget> children, dock;
  final String? cover;

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return Stack(
      children: [
        if (cover != null) Positioned.fill(child: BookSky(cover!)),
        ListView(
          padding: EdgeInsets.fromLTRB(
            16,
            safe.top + 58,
            16,
            safe.bottom + (dock.isEmpty ? 24 : 136),
          ),
          children: [
            for (final child in children)
              Padding(
                padding: const EdgeInsets.only(bottom: 16),
                child: AnimatedSize(
                  duration: motion(context, 420),
                  curve: curve,
                  alignment: Alignment.topCenter,
                  child: child,
                ),
              ),
          ],
        ),
        const TopFade(),
        if (dock.isNotEmpty) ...[
          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            height: safe.bottom + 150,
            child: const IgnorePointer(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    colors: [Color(0x00000000), Color(0xe6000000)],
                  ),
                ),
              ),
            ),
          ),
          Positioned(
            left: 12,
            right: 12,
            bottom: safe.bottom + 6,
            child: Column(mainAxisSize: MainAxisSize.min, children: dock),
          ),
        ],
      ],
    );
  }
}

class TopFade extends StatelessWidget {
  const TopFade({super.key});
  @override
  Widget build(BuildContext context) => Positioned(
    left: 0,
    right: 0,
    top: 0,
    height: MediaQuery.paddingOf(context).top + 58,
    child: IgnorePointer(
      child: ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (r) => const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Colors.white, Color(0xd9ffffff), Color(0x00ffffff)],
          stops: [0, .5, 1],
        ).createShader(r),
        child: const BookSkyTop(),
      ),
    ),
  );
}

class BookSkyTop extends StatelessWidget {
  const BookSkyTop({super.key});
  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          colors: [
            const Color(0xff17161a),
            Color.lerp(const Color(0xff17161a), tint.accent, .26)!,
          ],
        ),
      ),
    );
  }
}

class BookSky extends StatelessWidget {
  const BookSky(this.cover, {this.strength = .8, super.key});
  final String cover;
  final double strength;
  @override
  Widget build(BuildContext context) {
    final tint = BookTint.of(context);
    return RepaintBoundary(
      child: Stack(
        fit: StackFit.expand,
        children: [
          const ColoredBox(color: Colors.black),
          Opacity(
            opacity: strength,
            child: ImageFiltered(
              imageFilter: ui.ImageFilter.blur(
                sigmaX: 46,
                sigmaY: 46,
                tileMode: TileMode.mirror,
              ),
              child: Ambient(
                seconds: 28,
                child: Jacket.painted(cover)
                    ? DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topLeft,
                            end: Alignment.bottomRight,
                            colors: [
                              Jacket.read(cover).$3,
                              Jacket.read(cover).$4,
                            ],
                          ),
                        ),
                      )
                    : Image.asset(cover, fit: BoxFit.cover),
                builder: (context, turn, child) => Transform.scale(
                  scale: 1.35 + .1 * wave(turn),
                  child: Transform.rotate(
                    angle: .16 * wave(turn),
                    child: child,
                  ),
                ),
              ),
            ),
          ),
          DecoratedBox(
            decoration: BoxDecoration(
              gradient: RadialGradient(
                center: const Alignment(.9, -1.05),
                radius: 1.25,
                colors: [
                  tint.accent.withValues(alpha: .34),
                  tint.accent.withValues(alpha: 0),
                ],
              ),
            ),
          ),
          const DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  Color(0x1a000000),
                  Color(0x59000000),
                  Color(0xb3000000),
                  Color(0xe6000000),
                  Color(0xff000000),
                ],
                stops: [0, .22, .45, .7, 1],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class BookHeader extends StatelessWidget {
  const BookHeader(this.title, this.detail, this.cover, {super.key});
  final String title, detail, cover;
  @override
  Widget build(BuildContext context) => Row(
    spacing: 16,
    children: [
      Jacket(cover),
      Expanded(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 4,
          children: [
            Text(
              title,
              style: type(
                34,
                weight: FontWeight.w700,
                color: cardInk,
                tracking: -1,
                height: 1.05,
              ),
            ),
            Text(
              detail,
              style: type(15, color: const Color(0xffd9d3d6), height: 1.3),
            ),
          ],
        ),
      ),
    ],
  );
}
