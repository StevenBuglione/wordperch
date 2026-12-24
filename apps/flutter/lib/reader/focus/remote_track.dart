import 'package:material_ui/material_ui.dart';

import '../../domain/read_share.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../listen_controller.dart';
import '../reading_session.dart';

class RemoteTrack extends StatelessWidget {
  const RemoteTrack(
    this.r,
    this.node,
    this.preview,
    this.chapter, {
    required this.label,
    this.player,
    this.status,
    required this.confirm,
    required this.jump,
    super.key,
  });
  final ReadingSession r;
  final FocusNode node;
  final ValueNotifier<double?> preview;
  final String chapter;
  final bool label;
  final String? status;
  final ListenController? player;
  final VoidCallback confirm;
  final ValueChanged<double> jump;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return ListenableBuilder(
      listenable: Listenable.merge([node, preview]),
      builder: (c, _) {
        final on = node.hasPrimaryFocus;
        final f = preview.value ?? player?.position ?? r.fraction;
        final percent = readPercent(f);
        final step = player?.seekStep ?? .025;
        final prior = (f - step).clamp(0.0, 1.0),
            next = (f + step).clamp(0.0, 1.0);
        String value(double v) =>
            player?.seekLabel(v) ??
            w.tvReaderPercentOfNamed('${readPercent(v)}%', chapter);
        final remaining = player?.minutesLeft ?? r.remaining.chapter;
        final brief = remaining == null
            ? '$percent%'
            : w.readerChapterBriefMinutesLeft(percent, remaining);
        return Focus(
          focusNode: node,
          child: Semantics(
            label: w.readerGesturesReadingPosition,
            hint: on ? w.readerGesturesRemoteHint : null,
            slider: true,
            value: value(f),
            onIncrease: f < 1 ? () => jump(next) : null,
            onDecrease: f > 0 ? () => jump(prior) : null,
            increasedValue: value(next),
            decreasedValue: value(prior),
            onTap: confirm,
            child: ExcludeSemantics(
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: () => on ? confirm() : node.requestFocus(),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    SizedBox(
                      height: 28,
                      child: LayoutBuilder(
                        builder: (c, box) => Stack(
                          alignment: Alignment.centerLeft,
                          children: [
                            AnimatedContainer(
                              duration: motion(c, 170),
                              height: on ? 16 : 9,
                              child: LinearProgressIndicator(
                                value: f,
                                color: white,
                                backgroundColor: Colors.white24,
                                borderRadius: BorderRadius.circular(24),
                              ),
                            ),
                            if (on)
                              Positioned(
                                left: (box.maxWidth - 30) * f,
                                child: DecoratedBox(
                                  decoration: BoxDecoration(
                                    shape: BoxShape.circle,
                                    color: white,
                                    border: Border.all(width: 3, color: base),
                                  ),
                                  child: const SizedBox.square(dimension: 30),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                    gap(8),
                    if (on || label || status != null)
                      SizedBox(
                        height: 36,
                        child: Row(
                          children: [
                            if (on)
                              Expanded(
                                child: text(
                                  value(f),
                                  25,
                                  bold: true,
                                  lines: 1,
                                  phone: PhoneText.heading,
                                ),
                              ),
                            if (!on && status != null)
                              Expanded(
                                child: text(
                                  status!,
                                  24,
                                  color: gold,
                                  lines: 1,
                                  phone: PhoneText.heading,
                                ),
                              )
                            else if (!on)
                              const Spacer(),
                            Flexible(
                              child: Align(
                                alignment: Alignment.centerRight,
                                child: text(
                                  on
                                      ? w.readerGesturesRemoteHint
                                      : label
                                      ? brief
                                      : '',
                                  24,
                                  color: muted,
                                  lines: 1,
                                  phone: PhoneText.heading,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
