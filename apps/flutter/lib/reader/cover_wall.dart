import 'dart:typed_data';
import 'package:flutter/material.dart';
import '../data/api.dart';
import '../kit.dart';

/// The public showcase carries numbered positions only. Never ask the
/// signed-in catalog for covers while waiting for authentication.
Future<List<Uint8List>> showcase(Api api) async {
  try {
    final response = await api.get(Operation.showcase);
    final slots = (response['covers'] as List? ?? [])
        .whereType<String>()
        .where((s) => RegExp(r'^showcase/[0-9]{1,2}$').hasMatch(s))
        .map((s) => s.substring(9))
        .toSet();
    final loaded = await Future.wait(
      slots.map((slot) async {
        try {
          final reply = await api.call(
            Operation.showcaseCover,
            path: {'slot': slot},
          );
          if (reply.bytes.isNotEmpty) return reply.bytes;
        } on ApiFailure {
          /* Keep the other slots. */
        }
        return null;
      }),
    );
    return loaded.nonNulls.toList();
  } on ApiFailure {
    return [];
  }
}

const _bindings = [
  0xff3e6650,
  0xff8e3c36,
  0xff2f4670,
  0xffb08a3e,
  0xff65406b,
  0xff3d6a72,
  0xff7a5f44,
  0xff50505e,
  0xffa0613a,
  0xff345955,
  0xff733f4d,
  0xff495f8f,
];

class CoverWall extends StatefulWidget {
  const CoverWall(this.api, this.child, {super.key});
  final Api api;
  final Widget child;
  @override
  State<CoverWall> createState() => _Wall();
}

class _Wall extends State<CoverWall> {
  late final loaded = showcase(widget.api);
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      ExcludeSemantics(
        child: IgnorePointer(
          child: RepaintBoundary(
            child: LayoutBuilder(
              builder: (c, b) {
                final tv = widget.api.isDisplay,
                    phone = !tv && b.maxWidth < 600;
                if (!tv && b.maxHeight < 540) {
                  return const ColoredBox(color: base);
                }
                final (w, h, g, x, y, opacity) = tv
                    ? (260.0, 370.0, 28.0, -120.0, -160.0, .3)
                    : phone
                    ? (88.0, 132.0, 6.0, -30.0, -74.0, 1.0)
                    : (150.0, 225.0, 18.0, -40.0, -92.0, .16);
                final across = tv
                    ? 8
                    : phone
                    ? 5
                    : 8;
                return Stack(
                  fit: StackFit.expand,
                  children: [
                    FutureBuilder<List<Uint8List>>(
                      future: loaded,
                      builder: (c, data) {
                        final covers = data.data ?? const <Uint8List>[];
                        return AnimatedOpacity(
                          duration: MediaQuery.disableAnimationsOf(c)
                              ? Duration.zero
                              : const Duration(milliseconds: 420),
                          opacity: data.hasData ? opacity : 0,
                          child: Stack(
                            children: [
                              for (
                                int i = 0;
                                i < across * (tv || phone ? 3 : 6);
                                i++
                              )
                                Positioned(
                                  left:
                                      x +
                                      (i % across) * (w + g) -
                                      (!phone && (i ~/ across).isOdd
                                          ? w / 3
                                          : 0),
                                  top:
                                      y +
                                      (i ~/ across) * (h + g) -
                                      (phone && (i % across).isOdd ? 30 : 0),
                                  width: w,
                                  height: h,
                                  child: ClipRRect(
                                    borderRadius: BorderRadius.circular(
                                      tv
                                          ? 10
                                          : phone
                                          ? 6
                                          : 7,
                                    ),
                                    child: _binding(i * 7 + 3, covers),
                                  ),
                                ),
                            ],
                          ),
                        );
                      },
                    ),
                    DecoratedBox(
                      decoration: BoxDecoration(
                        gradient: phone
                            ? LinearGradient(
                                begin: Alignment.topCenter,
                                end: Alignment.bottomCenter,
                                colors: [
                                  base.withValues(alpha: .70),
                                  base.withValues(alpha: .95),
                                  base,
                                ],
                                stops: [
                                  0,
                                  140 / b.maxHeight,
                                  240 / b.maxHeight,
                                ],
                              )
                            : RadialGradient(
                                radius: 1.1,
                                colors: tv
                                    ? [base.withValues(alpha: .80), base]
                                    : [
                                        base.withValues(alpha: .96),
                                        base.withValues(alpha: .6),
                                      ],
                              ),
                      ),
                    ),
                  ],
                );
              },
            ),
          ),
        ),
      ),
      widget.child,
    ],
  );
  Widget _binding(int id, List<Uint8List> covers) {
    final tone = Color(_bindings[id % _bindings.length]);
    final placeholder = DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [tone, Color.lerp(tone, Colors.black, .3)!],
        ),
      ),
    );
    if (covers.isEmpty) return placeholder;
    return Image.memory(
      covers[id % covers.length],
      cacheWidth: widget.api.isDisplay ? 520 : 300,
      fit: BoxFit.cover,
      errorBuilder: (_, _, _) => placeholder,
    );
  }
}
