import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/note_sheet.dart';
import '../../../domain/notebook_visuals/told.dart';
import '../../cover_tint.dart';
import '../../fit_words.dart';
import '../../haptics.dart';
import '../../press.dart';
import '../../tokens.dart';
import '../../worded_end.dart';
import 'copy.dart';
import 'line_glyph.dart';
import 'look.dart';
import 'note_sheet_view.dart';
import 'rule_list.dart';

class WayBody extends StatefulWidget {
  const WayBody({
    required this.way,
    required this.tint,
    required this.copy,
    required this.look,
    required this.keep,
    required this.leave,
    required this.undo,
    required this.show,
    required this.add,
    required this.change,
    required this.remove,
    this.book,
    this.talk,
    super.key,
  });
  final NotesWay way;
  final CoverTint tint;
  final NotebookCopy copy;
  final String? book;
  final ValueChanged<SheetLayout> look;
  final VoidCallback keep, leave, undo;
  final VoidCallback? talk;
  final ValueChanged<NoteRule> show, remove;
  final void Function(String words, {required bool only}) add;
  final void Function(NoteRule rule, String words, {required bool only}) change;

  @override
  State<WayBody> createState() => _WayBodyState();
}

class _WayBodyState extends State<WayBody> {
  final head = GlobalKey();

  @override
  void didUpdateWidget(WayBody old) {
    super.didUpdateWidget(old);
    if (widget.way.trial == null || old.way.trial != null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final shown = head.currentContext;
      if (!mounted || shown == null || _inView(shown)) return;
      unawaited(
        Scrollable.ensureVisible(
          shown,
          alignment: .14,
          duration: MediaQuery.disableAnimationsOf(context)
              ? Duration.zero
              : const Duration(milliseconds: 420),
          curve: NotebookLook.settle,
        ),
      );
    });
  }

  bool _inView(BuildContext shown) {
    final box = shown.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return false;
    final top = box.localToGlobal(Offset.zero).dy;
    final tall = MediaQuery.sizeOf(context).height;
    return top > tall * .1 && top < tall * .4;
  }

  NotebookCopy get copy => widget.copy;

  String _name(SheetLayout layout) => switch (layout) {
    SheetLayout.kept => copy.layoutKept,
    SheetLayout.questions => copy.layoutQuestions,
    SheetLayout.cards => copy.layoutCards,
  };
  String _about(SheetLayout layout) => switch (layout) {
    SheetLayout.kept => copy.layoutKeptAbout,
    SheetLayout.questions => copy.layoutQuestionsAbout,
    SheetLayout.cards => copy.layoutCardsAbout,
  };

  Widget _other(SheetLayout layout, NotebookLook style) => _Small(
    key: ValueKey(layout),
    note: widget.way.page.picture,
    layout: layout,
    look: style,
    tint: widget.tint,
    copy: copy,
    name: _name(layout),
    about: layout == widget.way.kept ? copy.wayNow : _about(layout),
    choose: () => widget.look(layout),
  );

  @override
  Widget build(BuildContext context) {
    final WayBody(:way, :tint, :keep, :leave) = widget;
    final style = NotebookLook.of(context, tint);
    final trial = way.trial, fresh = way.fresh;
    final stacked = stacksRows(context);
    final now = trial == null && !way.asking;
    final caption = trial != null
        ? copy.ruleTrial(trial.rule.words)
        : way.own
        ? copy.wayOwn
        : copy.waySample;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(copy.wayAbout, style: style.detail),
        const SizedBox(height: 24),
        Row(
          key: head,
          crossAxisAlignment: CrossAxisAlignment.baseline,
          textBaseline: TextBaseline.alphabetic,
          children: [
            Expanded(
              child: FitWords(
                trial == null ? _name(way.shown) : caption,
                style.strong,
              ),
            ),
            if (now && !stacked) Text(copy.wayNow, style: style.small),
          ],
        ),
        if (now && stacked) Text(copy.wayNow, style: style.small),
        if (trial == null)
          Text(caption, style: style.small)
        else if (way.leftOut > 0)
          Text(copy.ruleLeftOut(way.leftOut), style: style.small),
        const SizedBox(height: 12),
        _Picture(
          note: way.picture,
          layout: way.shown,
          look: style,
          tint: tint,
          copy: copy,
        ),
        AnimatedSize(
          duration: MediaQuery.disableAnimationsOf(context)
              ? Duration.zero
              : const Duration(milliseconds: 320),
          curve: NotebookLook.settle,
          alignment: Alignment.topCenter,
          child: trial != null && !trial.changes
              ? _Told(copy.ruleAlready, copy.done, leave, style)
              : way.looking && fresh == null
              ? _Waiting(copy.wayReady, style)
              : way.asking
              ? Padding(
                  padding: const EdgeInsets.only(top: 14),
                  child: _Asked(
                    look: style,
                    yes: trial == null ? copy.wayKeep : copy.ruleApply,
                    no: trial == null ? copy.wayNotNow : copy.ruleLeave,
                    under: trial == null ? null : copy.ruleHere,
                    keep: keep,
                    leave: leave,
                  ),
                )
              : way.changed
              ? _Told(
                  way.followed ? copy.ruleChanged : copy.wayChanged,
                  copy.undo,
                  widget.undo,
                  style,
                )
              : const SizedBox(width: double.infinity),
        ),
        if (trial == null) ...[
          const SizedBox(height: 22),
          if (stacked)
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 22,
              children: [
                for (final layout in way.others) _other(layout, style),
              ],
            )
          else
            IntrinsicHeight(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 12,
                children: [
                  for (final layout in way.others)
                    Expanded(child: _other(layout, style)),
                ],
              ),
            ),
        ],
        const SizedBox(height: 34),
        RuleList(
          rules: way.rules,
          tint: tint,
          copy: copy,
          book: widget.book,
          add: widget.add,
          change: widget.change,
          remove: widget.remove,
        ),
        if (fresh != null && trial == null)
          if (way.looking)
            _Waiting(copy.ruleLooking, style)
          else if (way.canShow)
            _Told(
              copy.ruleFresh,
              copy.ruleShow,
              () => widget.show(fresh),
              style,
            )
          else
            _Told(copy.ruleFresh, null, null, style),
        if (widget.talk case final talk?) ...[
          const SizedBox(height: 26),
          Press(
            told([copy.wayTalk, copy.wayTalkAbout]),
            talk,
            DecoratedBox(
              decoration: style.tinted(style.firstOrb),
              child: Padding(
                padding: const EdgeInsets.all(18),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    LineGlyph(
                      Icons.mic_none,
                      beside: style.strong,
                      size: 22,
                      gap: 12,
                      color: style.ink,
                    ),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 3,
                        children: [
                          Text(copy.wayTalk, style: style.strong),
                          Text(copy.wayTalkAbout, style: style.onTint),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
            radius: UiCorner.group,
            grow: false,
          ),
        ],
      ],
    );
  }
}

class _Told extends StatelessWidget {
  const _Told(this.words, this.label, this.run, this.look);
  final String words;
  final String? label;
  final VoidCallback? run;
  final NotebookLook look;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 10),
    child: SizedBox(
      width: double.infinity,
      child: Wrap(
        crossAxisAlignment: WrapCrossAlignment.center,
        alignment: WrapAlignment.spaceBetween,
        children: [
          Semantics(liveRegion: true, child: Text(words, style: look.detail)),
          if ((label, run) case (final label?, final run?))
            _Word(label, run, look),
        ],
      ),
    ),
  );
}

class _Waiting extends StatelessWidget {
  const _Waiting(this.words, this.look);
  final String words;
  final NotebookLook look;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 10),
    child: Row(
      children: [
        Expanded(
          child: Semantics(
            liveRegion: true,
            child: Text(words, style: look.detail),
          ),
        ),
        const Padding(
          padding: EdgeInsets.all(11),
          child: SizedBox.square(
            dimension: 22,
            child: CircularProgressIndicator.adaptive(strokeWidth: 2),
          ),
        ),
      ],
    ),
  );
}

class _Word extends StatelessWidget {
  const _Word(this.label, this.run, this.look);
  final String label;
  final VoidCallback run;
  final NotebookLook look;

  @override
  Widget build(BuildContext context) => Press(
    label,
    run,
    ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44, minWidth: 48),
      child: Center(
        widthFactor: 1,
        child: Text(label, style: look.strong.copyWith(color: look.first)),
      ),
    ),
    grow: false,
  );
}

class _Asked extends StatelessWidget {
  const _Asked({
    required this.look,
    required this.yes,
    required this.no,
    required this.keep,
    required this.leave,
    this.under,
  });
  final NotebookLook look;
  final String yes, no;
  final String? under;
  final VoidCallback keep, leave;

  Widget _pill(String label, VoidCallback run, {bool first = false}) => Press(
    switch (under) {
      final more? when first => told([label, more]),
      _ => label,
    },
    () {
      Haptics.press();
      run();
    },
    DecoratedBox(
      decoration: first
          ? BoxDecoration(
              color: look.ink,
              borderRadius: BorderRadius.circular(UiCorner.menu),
            )
          : look.card(radius: UiCorner.menu),
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 50),
        child: Center(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: Text(
              label,
              textAlign: TextAlign.center,
              style: look.strong.copyWith(
                fontSize: 16,
                height: 1.15,
                color: first ? look.canvas : null,
              ),
            ),
          ),
        ),
      ),
    ),
    radius: UiCorner.menu,
    grow: false,
  );

  @override
  Widget build(BuildContext context) {
    final yesPill = _pill(yes, keep, first: true), noPill = _pill(no, leave);
    final small = switch (under) {
      final words? => ExcludeSemantics(child: Text(words, style: look.small)),
      null => null,
    };
    if (MediaQuery.textScalerOf(context).scale(16) > 21) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [yesPill, ?small, noPill],
      );
    }
    final row = IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 10,
        children: [
          Expanded(flex: 3, child: yesPill),
          Expanded(flex: 2, child: noPill),
        ],
      ),
    );
    if (small == null) return row;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 8,
      children: [row, small],
    );
  }
}

class _Picture extends StatelessWidget {
  const _Picture({
    required this.note,
    required this.layout,
    required this.look,
    required this.tint,
    required this.copy,
  });
  final SheetNote note;
  final SheetLayout layout;
  final NotebookLook look;
  final CoverTint tint;
  final NotebookCopy copy;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: look.card(),
    child: Padding(
      padding: const EdgeInsets.fromLTRB(18, 18, 18, 12),
      child: NoteSheetView(note: note, layout: layout, tint: tint, copy: copy),
    ),
  );
}

class _Small extends StatelessWidget {
  const _Small({
    required this.note,
    required this.layout,
    required this.look,
    required this.tint,
    required this.copy,
    required this.name,
    required this.about,
    required this.choose,
    super.key,
  });
  final SheetNote note;
  final SheetLayout layout;
  final NotebookLook look;
  final CoverTint tint;
  final NotebookCopy copy;
  final String name, about;
  final VoidCallback choose;

  static const _whole = 330.0, _tall = 176.0;

  @override
  Widget build(BuildContext context) => Press(
    told([name, about]),
    choose,
    Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(
          height: _tall,
          width: double.infinity,
          child: DecoratedBox(
            decoration: look.card(radius: UiCorner.group),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(UiCorner.group),
              child: LayoutBuilder(
                builder: (context, room) {
                  final scale = (room.maxWidth - 24) / _whole;
                  return ShaderMask(
                    blendMode: BlendMode.dstIn,
                    shaderCallback: (box) => const LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      stops: [.7, 1],
                      colors: [Colors.white, Colors.transparent],
                    ).createShader(box),
                    child: OverflowBox(
                      alignment: Alignment.topLeft,
                      minWidth: _whole,
                      maxWidth: _whole,
                      minHeight: 0,
                      maxHeight: double.infinity,
                      child: Transform(
                        transform: Matrix4.identity()
                          ..translateByDouble(12, 12, 0, 1)
                          ..scaleByDouble(scale, scale, 1, 1),
                        child: ExcludeSemantics(
                          child: IgnorePointer(
                            child: MediaQuery.withNoTextScaling(
                              child: NoteSheetView(
                                note: note,
                                layout: layout,
                                tint: tint,
                                copy: copy,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  );
                },
              ),
            ),
          ),
        ),
        const SizedBox(height: 10),
        FitWords(name, look.strong),
        const SizedBox(height: 2),
        FitWords(about, look.small),
      ],
    ),
    radius: UiCorner.group,
    grow: false,
  );
}
