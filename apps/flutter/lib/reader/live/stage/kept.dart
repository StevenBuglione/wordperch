import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart' show Json;
import '../../../domain/stage_event.dart';
import '../../../kit.dart';
import '../../../ui/a2ui/stage_show.dart';
import '../../../ui/clear_top.dart';
import '../../../ui/cover_tint.dart';
import '../../../ui/stage/anchors.dart';
import '../../../ui/stage/edge_words.dart' show StageArea;
import '../../../ui/stage/look.dart';
import '../../i18n/language.dart';
import 'copy.dart';

String keptSource(BuildContext context, Json moment) {
  final words = context.words;
  final chapter = (moment['chapter'] as num?)?.toInt();
  return switch (StageSource.named(moment['source'])) {
    StageSource.quoted when chapter != null => words.liveChapter(chapter),
    StageSource.reading when chapter != null => words.liveBasedOn(chapter),
    StageSource.reading when moment['by'] is String => words.liveFrom(
      moment['by'],
    ),
    StageSource.whatIf => words.liveWhatIf,
    _ => '',
  };
}

typedef KeepPicture = Future<void> Function(BuildContext context, Json picture);
typedef KeptAct = (String label, IconData icon, VoidCallback run);

void openKept(
  BuildContext context,
  List<Json> moments,
  CoverTint? colors,
  int at, {
  KeepPicture? keep,
  List<KeptAct> acts = const [],
  VoidCallback? visit,
}) => unawaited(
  Navigator.of(context, rootNavigator: true).push(
    PageRouteBuilder<void>(
      transitionDuration: motion(context, 320),
      reverseTransitionDuration: motion(context, 220),
      pageBuilder: (_, _, _) =>
          _KeptPages(moments, colors, at, keep, acts, visit),
      transitionsBuilder: (_, shown, _, child) =>
          FadeTransition(opacity: shown, child: child),
    ),
  ),
);

class KeptMoments extends StatelessWidget {
  const KeptMoments(this.moments, this.colors, {this.keep, super.key});
  final List<Json> moments;
  final CoverTint? colors;
  final KeepPicture? keep;

  void _open(BuildContext context, int at) =>
      openKept(context, moments, colors, at, keep: keep);

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final scaler = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.5);
    const wide = 208.0, tall = 268.0;
    return Padding(
      padding: const EdgeInsets.only(top: 12, bottom: 6),
      child: SizedBox(
        height: tall + 12 + scaler.scale(15) * 1.32 * 3 + 4,
        child: OverflowBox(
          maxWidth: MediaQuery.sizeOf(context).width,
          child: ListView.separated(
            scrollDirection: Axis.horizontal,
            padding: const EdgeInsets.symmetric(horizontal: 20),
            itemCount: moments.length,
            separatorBuilder: (_, _) => const SizedBox(width: 14),
            itemBuilder: (context, i) {
              final plain = '${moments[i]['plain']}';
              return SizedBox(
                width: wide,
                child: Press(
                  plain,
                  () => _open(context, i),
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      ClipRRect(
                        borderRadius: BorderRadius.circular(22),
                        child: SizedBox(
                          width: wide,
                          height: tall,
                          child: FittedBox(
                            child: SizedBox(
                              width: 380,
                              height: 380 * tall / wide,
                              child: _KeptPicture(
                                moments[i],
                                colors,
                                inset: 22,
                              ),
                            ),
                          ),
                        ),
                      ),
                      gap(12),
                      Text(
                        plain,
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                        textScaler: scaler,
                        style: type(15, color: tone.secondary, height: 1.32),
                      ),
                    ],
                  ),
                  grow: false,
                  radius: UiCorner.group,
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}

class _KeptPicture extends StatefulWidget {
  const _KeptPicture(this.moment, this.colors, {required this.inset});
  final Json moment;
  final CoverTint? colors;
  final double inset;

  @override
  State<_KeptPicture> createState() => _KeptPictureState();
}

class _KeptPictureState extends State<_KeptPicture> {
  final show = StageShow();
  final anchors = StageAnchors();

  @override
  void initState() {
    super.initState();
    show.apply(StageEvent.fromJson(widget.moment));
  }

  @override
  void dispose() {
    show.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final tint =
        widget.colors ??
        CoverTint(tone.secondary, tone.secondary, tone == Tones.paper);
    final view = show.live?.view;
    Color wash(Color color, double much) =>
        Color.alphaBlend(color.withValues(alpha: much), tone.navigationCanvas);
    return RepaintBoundary(
      child: DecoratedBox(
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topRight,
            end: Alignment.bottomLeft,
            stops: const [0, .42, .8],
            colors: [
              wash(tint.start, .46),
              wash(tint.end, .22),
              tone.navigationCanvas,
            ],
          ),
        ),
        child: view == null
            ? const SizedBox.expand()
            : ExcludeSemantics(
                child: IgnorePointer(
                  child: Padding(
                    padding: EdgeInsets.symmetric(vertical: widget.inset),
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
    );
  }
}

class _KeptPages extends StatefulWidget {
  const _KeptPages(
    this.moments,
    this.colors,
    this.first,
    this.keep,
    this.acts,
    this.visit,
  );
  final List<Json> moments;
  final CoverTint? colors;
  final int first;
  final KeepPicture? keep;
  final List<KeptAct> acts;
  final VoidCallback? visit;

  @override
  State<_KeptPages> createState() => _KeptPagesState();
}

class _KeptPagesState extends State<_KeptPages> {
  late final pages = PageController(initialPage: widget.first);

  @override
  void dispose() {
    pages.dispose();
    super.dispose();
  }

  VoidCallback _leaving(VoidCallback run) => () {
    Navigator.of(context).pop();
    run();
  };

  Widget _picture(Json moment, EdgeInsets edge) => Semantics(
    container: true,
    sortKey: const OrdinalSortKey(0),
    label: '${moment['plain']}',
    image: true,
    child: _KeptPicture(moment, widget.colors, inset: edge.top + 64),
  );

  Widget _read(Json moment, String source, Tones tone, EdgeInsets edge) =>
      LayoutBuilder(
        builder: (context, box) => ClearTop(
          clock: ClearTop.status(context),
          child: SingleChildScrollView(
            padding: EdgeInsets.only(bottom: edge.bottom + 24),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SizedBox(
                  height: math.max(420, box.maxHeight * .72),
                  child: _picture(moment, edge),
                ),
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: StageLook.margin,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 16,
                    children: [
                      ExcludeSemantics(
                        child: Text(
                          '${moment['plain']}',
                          style: type(17, color: tone.ink, height: 1.42),
                        ),
                      ),
                      if (source.isNotEmpty) _source(source, tone),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      );

  Widget _source(String source, Tones tone) {
    final line = Text(
      source,
      style: type(
        15,
        weight: widget.visit == null ? null : FontWeight.w500,
        color: widget.visit == null ? tone.secondary : tone.accent,
        height: 1.3,
      ),
    );
    return switch (widget.visit) {
      null => Semantics(container: true, child: line),
      final visit => Press(
        source,
        _leaving(visit),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            widthFactor: 1,
            child: line,
          ),
        ),
        grow: false,
        radius: 8,
      ),
    };
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final edge = MediaQuery.paddingOf(context);
    final keep = widget.keep;
    final acts = <KeptAct>[
      if (keep != null)
        (
          context.words.answerKeep,
          Icons.edit_note,
          () => unawaited(keep(context, widget.moments[pages.page!.round()])),
        ),
      for (final (label, icon, run) in widget.acts)
        (label, icon, _leaving(run)),
    ];
    return Material(
      color: tone.navigationCanvas,
      child: Stack(
        children: [
          PageView.builder(
            controller: pages,
            itemCount: widget.moments.length,
            itemBuilder: (context, i) {
              final moment = widget.moments[i];
              final source = keptSource(context, moment);
              final large = MediaQuery.textScalerOf(context).scale(17) > 24;
              if (large) return _read(moment, source, tone, edge);
              return Stack(
                fit: StackFit.expand,
                children: [
                  _picture(moment, edge),
                  if (source.isNotEmpty)
                    Positioned(
                      left: StageLook.margin,
                      right: StageLook.margin,
                      bottom: edge.bottom + 16,
                      child: Semantics(
                        container: true,
                        explicitChildNodes: true,
                        sortKey: const OrdinalSortKey(1),
                        child: _source(source, tone),
                      ),
                    ),
                ],
              );
            },
          ),
          if (acts.isNotEmpty)
            Positioned(
              top: edge.top + 8,
              left: 16,
              child: GlassSurface(
                radius: UiCorner.group,
                overArtwork: true,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    for (final (label, icon, run) in acts)
                      circle(label, icon, run, flat: true),
                  ],
                ),
              ),
            ),
          Positioned(
            top: edge.top + 8,
            right: 16,
            child: GlassSurface(
              radius: UiCorner.group,
              overArtwork: true,
              child: circle(
                context.words.composerCloseAdd,
                Icons.close,
                () => Navigator.of(context).pop(),
                flat: true,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
