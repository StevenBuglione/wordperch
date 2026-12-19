import 'package:flutter/material.dart';

import '../kit.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

class PageModes extends StatefulWidget {
  const PageModes(this.r, this.dismiss, {super.key});
  final ReadingSession r;
  final VoidCallback dismiss;
  @override
  State<PageModes> createState() => _PageModesState();
}

class _PageModesState extends State<PageModes> {
  int get selected => widget.r.focus ? 0 : 2;
  late int hover = selected;
  void change(int i) {
    widget.dismiss();
    if (i == selected) return;
    if (i == 0) widget.r.mode(true);
    if (i == 2) widget.r.mode(false);
    if (i == 1) widget.r.listen();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final words = context.words;
    final tones = Tones.of(context);
    final labels = [
      words.settingsFocus,
      words.settingsListen,
      words.settingsPage,
    ];
    return Center(
      heightFactor: 1,
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: d.w < 360
              ? 168
              : d.mobile
              ? 216
              : 258,
        ),
        child: GlassSurface(
          child: LayoutBuilder(
            builder: (context, box) {
              final width = box.maxWidth / 3;
              return GestureDetector(
                onHorizontalDragUpdate: (e) => setState(
                  () =>
                      hover = (e.localPosition.dx / width).floor().clamp(0, 2),
                ),
                onHorizontalDragCancel: () => setState(() => hover = selected),
                onHorizontalDragEnd: (_) => change(hover),
                child: Stack(
                  children: [
                    AnimatedPositioned(
                      left: width * hover,
                      top: 5,
                      duration: MediaQuery.disableAnimationsOf(context)
                          ? Duration.zero
                          : const Duration(milliseconds: 150),
                      curve: Curves.easeOut,
                      child: Container(
                        width: width,
                        height: 34,
                        decoration: BoxDecoration(
                          color: tones.ink.withValues(
                            alpha: tones == Tones.contrast ? 1 : .14,
                          ),
                          borderRadius: BorderRadius.circular(20),
                        ),
                      ),
                    ),
                    Row(
                      children: [
                        for (final (i, label) in labels.indexed)
                          Expanded(
                            child: Semantics(
                              selected: i == selected,
                              child: Press(
                                label,
                                () => change(i),
                                SizedBox(
                                  height: 44,
                                  child: Center(
                                    child: FittedBox(
                                      fit: BoxFit.scaleDown,
                                      child: text(
                                        label,
                                        14,
                                        bold: true,
                                        color: i == hover
                                            ? tones == Tones.contrast
                                                  ? tones.canvas
                                                  : tones.ink
                                            : tones.secondary,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ],
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}
