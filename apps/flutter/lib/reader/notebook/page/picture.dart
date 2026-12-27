import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/picture_words.dart';
import '../../../domain/stage_event.dart';
import '../../../ui/a2ui/stage_show.dart';
import '../../../ui/adaptive.dart' show displayOf;
import '../../../ui/stage/anchors.dart';
import '../../../ui/stage/edge_words.dart' show StageArea;
import '../../../ui/stage/look.dart';
import '../../i18n/language.dart';
import '../../live/stage/copy.dart';
import 'look.dart';

class PagePicture extends StatefulWidget {
  const PagePicture(this.block, this.look, {super.key});
  final PageBlock block;
  final PageLook look;

  @override
  State<PagePicture> createState() => _PagePictureState();
}

class _PagePictureState extends State<PagePicture>
    with AutomaticKeepAliveClientMixin {
  StageShow? show;
  final anchors = StageAnchors();

  @override
  bool get wantKeepAlive => true;

  @override
  void initState() {
    super.initState();
    _draw();
  }

  @override
  void didUpdateWidget(PagePicture old) {
    super.didUpdateWidget(old);
    if (!mapEquals(old.block.fields, widget.block.fields)) _draw();
  }

  void _draw() {
    show?.dispose();
    show = null;
    final picture = pictureOf(widget.block);
    if (picture == null) return;
    final next = StageShow();
    try {
      next.apply(StageEvent.fromJson(picture));
    } on Object catch (error) {
      debugPrint('Notebook picture: $error');
    }
    show = next;
  }

  @override
  void dispose() {
    show?.dispose();
    super.dispose();
  }

  static double _tall(String kind) => switch (kind) {
    'Ties' => 400,
    'Count' => 340,
    'Passage' => 330,
    _ => 420,
  };

  static double _wide(BuildContext context, double column) {
    final screen = MediaQuery.sizeOf(context).width;
    return displayOf(context).roomy
        ? math.min(screen, column + 2 * StageLook.margin)
        : screen;
  }

  @override
  Widget build(BuildContext context) {
    super.build(context);
    final look = widget.look;
    final live = show?.live;
    if (live == null) {
      return SizedBox(
        width: double.infinity,
        child: Text(widget.block.text, style: look.style(null)),
      );
    }
    final scale = MediaQuery.textScalerOf(context).scale(16) / 16;
    final tall = _tall(live.kind) * (1 + (scale - 1).clamp(0, 1) * .5);
    return Semantics(
      image: true,
      label: widget.block.text,
      child: ExcludeSemantics(
        child: IgnorePointer(
          child: RepaintBoundary(
            child: SizedBox(
              height: tall,
              child: LayoutBuilder(
                builder: (context, room) => OverflowBox(
                  maxWidth: _wide(context, room.maxWidth),
                  child: StageScope(
                    look: StageLook.from(look.tone, look.tint),
                    anchors: anchors,
                    copy: ReaderStageCopy(context.words),
                    still: true,
                    settled: true,
                    asking: true,
                    touch: (_, _, _) {},
                    child: StageArea(live.view),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
