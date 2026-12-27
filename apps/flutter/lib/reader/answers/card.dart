import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../domain/stage_event.dart';
import '../../kit.dart';
import '../../ui/a2ui/stage_show.dart';
import '../../ui/answer_card.dart';
import '../../ui/cover_tint.dart';
import '../../ui/stage/anchors.dart';
import '../../ui/stage/edge_words.dart' show StageArea;
import '../../ui/stage/look.dart';
import '../i18n/language.dart';
import '../live/stage/copy.dart';
import '../live/stage/kept.dart';
import 'look.dart';

class PictureCard extends StatefulWidget {
  const PictureCard(
    this.moment,
    this.colors, {
    required this.ask,
    this.keep,
    super.key,
  });
  final Json moment;
  final CoverTint? colors;
  final ValueChanged<String> ask;
  final KeepPicture? keep;

  @override
  State<PictureCard> createState() => _PictureCardState();
}

class _PictureCardState extends State<PictureCard> {
  StageShow show = StageShow();
  final anchors = StageAnchors();

  @override
  void initState() {
    super.initState();
    show.apply(StageEvent.fromJson(widget.moment));
  }

  @override
  void didUpdateWidget(PictureCard old) {
    super.didUpdateWidget(old);
    if (identical(old.moment, widget.moment) ||
        jsonEncode(old.moment) == jsonEncode(widget.moment)) {
      return;
    }
    show.dispose();
    show = StageShow()..apply(StageEvent.fromJson(widget.moment));
  }

  @override
  void dispose() {
    show.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final plain = '${widget.moment['plain'] ?? ''}';
    final view = show.live?.view;
    if (view == null) {
      return Text(plain, style: AnswerType.of(context).body);
    }
    final tone = Tones.of(context);
    final tint =
        widget.colors ??
        CoverTint(tone.secondary, tone.secondary, tone == Tones.paper);
    return SelectionContainer.disabled(
      child: AnswerCard(
        label:
            widget.moment['title'] as String? ??
            keptSource(context, widget.moment),
        plain: plain,
        clip: Clip.antiAlias,
        open: () => openKept(
          context,
          [widget.moment],
          widget.colors,
          0,
          keep: widget.keep,
        ),
        child: _told(
          context,
          plain,
          SizedBox(
            height: 268,
            width: double.infinity,
            child: ExcludeSemantics(
              child: IgnorePointer(
                child: OverflowBox(
                  maxWidth: 322 + 2 * StageLook.margin,
                  minWidth: 322 + 2 * StageLook.margin,
                  child: MediaQuery.withClampedTextScaling(
                    maxScaleFactor: 1.2,
                    child: StageScope(
                      look: StageLook.from(tone, tint),
                      anchors: anchors,
                      copy: ReaderStageCopy(context.words),
                      still: true,
                      settled: true,
                      asking: true,
                      touch: (_, _, _) {},
                      child: StageArea(view),
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _told(BuildContext context, String plain, Widget drawing) {
    final large = MediaQuery.textScalerOf(context).scale(17) > 24;
    if (!large || plain.isEmpty) return drawing;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        drawing,
        gap(14),
        ExcludeSemantics(
          child: Text(plain, style: AnswerType.of(context).body),
        ),
      ],
    );
  }
}
