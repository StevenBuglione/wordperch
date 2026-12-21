import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/navigation.dart';
import '../../catalog/jacket.dart';
import '../library/covers.dart';
import 'reading_controller.dart';

const _accent = Color(0xffffca83);

class RemotePlayer extends StatelessWidget {
  const RemotePlayer(this.d, {super.key, required this.watch});
  final Display d;
  final bool watch;
  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingController>();
    final w = watch ? 206.0 : 760.0, h = watch ? 248.0 : 398.0;
    final chapter = text(
      'Chapter ${r.chapter + 1}',
      watch ? 14 : 22,
      color: _accent,
    );
    final title = text(
      r.title,
      watch ? 17 : 36,
      book: !watch,
      bold: watch,
      lines: 2,
      align: watch ? TextAlign.center : TextAlign.left,
    );
    final seconds = 258 + r.word;
    final time = text(
      '${seconds ~/ 60}:${(seconds % 60).toString().padLeft(2, "0")}   /   12:08',
      watch ? 14 : 20,
      color: muted,
    );
    final fraction = ((18 + r.word) / 50).clamp(0.0, 1.0);
    return Padding(
      padding: EdgeInsets.fromLTRB(d.gutter, d.top, d.gutter, d.bottom),
      child: Column(
        children: [
          Row(
            children: [
              circle(
                'Back',
                Icons.chevron_left,
                context.read<AppNavigation>().back,
                size: d.couch ? 68 : 44,
                flat: true,
              ),
              gap(12),
              text(watch ? 'Watch' : 'Car', d.meta, bold: true),
            ],
          ),
          Expanded(
            child: LayoutBuilder(
              builder: (context, box) {
                final scale = math.min(
                  watch ? 2.2 : 1.45,
                  math.min(box.maxWidth / w, box.maxHeight / h),
                );
                return Center(
                  child: SizedBox(
                    width: w * scale,
                    height: h * scale,
                    child: FittedBox(
                      child: Container(
                        width: w,
                        height: h,
                        decoration: BoxDecoration(
                          color: const Color(0xff0c0d0f),
                          border: Border.all(
                            width: watch ? 5 : 2,
                            color: const Color(0xff45464a),
                          ),
                          borderRadius: BorderRadius.circular(watch ? 48 : 28),
                        ),
                        child: watch
                            ? Column(
                                mainAxisAlignment: MainAxisAlignment.center,
                                children: [
                                  chapter,
                                  gap(6),
                                  title,
                                  gap(6),
                                  Stack(
                                    alignment: Alignment.center,
                                    children: [
                                      SizedBox.square(
                                        dimension: 78,
                                        child: CircularProgressIndicator(
                                          value: fraction,
                                          strokeWidth: 3,
                                          backgroundColor: Colors.white12,
                                          color: _accent,
                                        ),
                                      ),
                                      _Transport(watch),
                                    ],
                                  ),
                                  gap(10),
                                  time,
                                ],
                              )
                            : Padding(
                                padding: const EdgeInsets.all(44),
                                child: Row(
                                  children: [
                                    Jacket(r.id, 182),
                                    gap(38),
                                    Expanded(
                                      child: Column(
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        mainAxisAlignment:
                                            MainAxisAlignment.center,
                                        children: [
                                          chapter,
                                          gap(15),
                                          title,
                                          gap(15),
                                          LinearProgressIndicator(
                                            value: fraction,
                                            color: _accent,
                                            backgroundColor: Colors.white12,
                                            minHeight: 6,
                                          ),
                                          gap(15),
                                          time,
                                          gap(15),
                                          _Transport(watch),
                                        ],
                                      ),
                                    ),
                                  ],
                                ),
                              ),
                      ),
                    ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

class _Transport extends StatelessWidget {
  const _Transport(this.watch);
  final bool watch;
  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingController>();
    Widget skip(int delta) => circle(
      delta < 0 ? 'Previous phrase' : 'Next phrase',
      delta < 0 ? Icons.replay : Icons.forward_rounded,
      () => r.seek(r.word + delta),
      size: watch ? 44 : 72,
      flat: true,
    );
    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceEvenly,
      children: [
        skip(-4),
        Press(
          r.active ? 'Pause' : 'Play',
          r.toggle,
          CircleAvatar(
            radius: watch ? 30 : 43,
            backgroundColor: _accent,
            child: WpGlyph(
              r.active ? Icons.pause : Icons.play_arrow_rounded,
              size: watch ? 34 : 52,
              color: base,
            ),
          ),
          first: true,
        ),
        skip(4),
      ],
    );
  }
}
