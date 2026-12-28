import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../speech/speech_input.dart';
import '../../ui/adaptive.dart';
import '../../ui/haptics.dart';
import '../../ui/hint_ink.dart';
import '../../ui/level_bars.dart';
import '../../ui/morph_mark.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../chat/message_length.dart';
import '../i18n/language.dart';
import '../live/stage.dart';
import '../live/talk.dart';
import '../wide/leave.dart';
import 'chips.dart';
import 'desk.dart';
import 'morph_button.dart';
import 'quote_block.dart';

class ComposerShape {
  const ComposerShape({
    required this.row,
    required this.field,
    required this.split,
    required this.extras,
    required this.trailing,
  });
  final double row, field, split, extras, trailing;
  double get height => math.max(row, field + (split * (row + 6)) + 18) + extras;

  static ComposerShape lerp(ComposerShape a, ComposerShape b, double t) =>
      ComposerShape(
        row: lerpDouble(a.row, b.row, t)!,
        field: lerpDouble(a.field, b.field, t)!,
        split: lerpDouble(a.split, b.split, t)!,
        extras: lerpDouble(a.extras, b.extras, t)!,
        trailing: lerpDouble(a.trailing, b.trailing, t)!,
      );

  bool same(ComposerShape other) =>
      row == other.row &&
      field == other.field &&
      split == other.split &&
      extras == other.extras &&
      trailing == other.trailing;
}

class Composer extends StatefulWidget {
  const Composer(
    this.desk, {
    required this.width,
    required this.settled,
    required this.room,
    required this.panel,
    required this.talk,
    this.live,
    this.clear = false,
    super.key,
  });
  final ChatDesk desk;
  final double width, settled, room;
  final bool clear;
  final ValueNotifier<ComposerPanel> panel;
  final VoidCallback? talk;
  final LiveTalk? live;

  @override
  State<Composer> createState() => ComposerState();
}

class ComposerState extends State<Composer> with TickerProviderStateMixin {
  late final settle = AnimationController(vsync: this, value: 1)
    ..addListener(_report);
  late final speech = SpeechInput();
  late final Future<bool> canDictate = speech.available();
  final scroll = ScrollController();
  bool dictating = false, split = false, _quiet = false;
  bool tall = false, long = false;
  ComposerShape? from, to;

  ChatDesk get desk => widget.desk;

  @override
  void initState() {
    super.initState();
    desk
      ..addListener(_refresh)
      ..moved.addListener(_left)
      ..draft.addListener(_typed);
    speech.words.addListener(_refresh);
    widget.live?.addListener(_refresh);
    desk.shown();
  }

  @override
  void dispose() {
    desk
      ..hidden()
      ..removeListener(_refresh)
      ..moved.removeListener(_left)
      ..draft.removeListener(_typed);
    widget.live?.removeListener(_refresh);
    speech.dispose();
    settle.dispose();
    scroll.dispose();
    super.dispose();
  }

  void _left() {
    if (dictating) cancelDictation();
  }

  void _refresh() {
    if (!mounted) return;
    setState(() {});
    _aim();
  }

  void _report() {
    if (_quiet) return;
    final height = shape.height;
    if (desk.height.value != height) desk.height.value = height;
  }

  void _typed() {
    final value = desk.draft.value;
    final cut = value.selection.isValid
        ? value.selection.end
        : value.text.length;
    final before = value.text.substring(0, cut);
    final current = widget.panel.value;
    final next = RegExp(r'^/\w*$').hasMatch(value.text)
        ? ComposerPanel.actions
        : RegExp(r'(?:^|\s)@[^\s]*$').hasMatch(before)
        ? ComposerPanel.models
        : current == ComposerPanel.add
        ? current
        : ComposerPanel.none;
    if (next != current) widget.panel.value = next;
    _refresh();
  }

  ComposerShape get shape {
    final end = to;
    if (end == null) {
      return const ComposerShape(
        row: 50,
        field: 22,
        split: 0,
        extras: 0,
        trailing: 88,
      );
    }
    return ComposerShape.lerp(
      from ?? end,
      end,
      Curves.easeOutCubic.transform(settle.value),
    );
  }

  TextStyle _style(BuildContext context) =>
      type(17, color: Tones.of(context).ink, optical: true, height: 1.3);

  bool get _hasText => desk.draft.text.isNotEmpty;

  double get _trailing {
    if (desk.unconnected) return 14;
    if (desk.answering) return _hasText ? 88 : 50;
    return _hasText && !split ? 50 : 88;
  }

  ComposerShape _target(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final style = _style(context);
    final line = scaler.scale(17) * 1.3;
    final row = math.max(50.0, line + 22);
    var words = desk.draft.text;
    if (dictating) words = speech.words.value;
    double measured(double width) {
      if (words.isEmpty) return line;
      final painter = TextPainter(
        text: TextSpan(text: words, style: style),
        textScaler: scaler,
        textDirection: Directionality.of(context),
        strutStyle: StrutStyle.fromTextStyle(style, forceStrutHeight: true),
      )..layout(maxWidth: math.max(40, width));
      final height = painter.height;
      painter.dispose();
      return height;
    }

    final narrow = widget.settled - 46 - (split ? 62 : 50) - 4;
    split = dictating
        ? false
        : words.contains('\n') || measured(narrow) > line * 1.5;
    const side = 62;
    long = split && measured(widget.settled - side) > line * 3.5;
    if (!long) tall = false;
    if (desk.roomy.value != tall) {
      scheduleMicrotask(() => desk.roomy.value = tall);
    }
    final quotes = _quotesShown(context);
    final chips = _chips.isNotEmpty;
    final taken =
        row + quotes + (chips ? ContextChip.heightOf(context) + 14 : 0);
    final lines = line * (scaler.scale(17) > 24 ? 4 : 7);
    final most = widget.clear
        ? math.max(line, math.min(lines, _room(taken, line)))
        : lines;
    return ComposerShape(
      row: row,
      field: dictating
          ? line
          : split
          ? tall
                ? _room(taken, widget.clear ? line : 140)
                : measured(widget.settled - side).clamp(line, most)
          : line,
      split: split ? 1 : 0,
      extras:
          quotes +
          (chips ? ContextChip.heightOf(context) + 14 : 0) +
          (desk.queue.length +
                  (_waiting ? 1 : 0) +
                  (_lengthy ? 1 : 0) +
                  (_refused ? 1 : 0)) *
              _queueRow(context) +
          (dictating && speech.words.value.isNotEmpty
              ? math.min(measured(widget.settled - 36), line * 4) + 16
              : 0),
      trailing: _trailing,
    );
  }

  static const _clear = 8.0, _own = 18.0;

  double _room(double taken, double least) =>
      math.max(least, widget.room - _clear - _own - taken);

  List<ChatAttachment> get _quotes => desk.unconnected || dictating
      ? const []
      : [...desk.attachments.where((item) => item.quoted)];

  double _quotesShown(BuildContext context) {
    final heights = [
      for (final item in _quotes)
        QuoteBlock.heightOf(context, item, widget.settled),
    ];
    if (heights.isEmpty) return 0;
    final whole = heights.reduce((sum, height) => sum + height);
    return math.min(whole, math.max(heights.last, widget.room * .45));
  }

  bool get _waiting => desk.offline && desk.hasDraft;

  bool get _lengthy => !dictating && nearLongest(desk.draft.text);

  bool get _refused => !dictating && !desk.unconnected && desk.refused;

  double _queueRow(BuildContext context) =>
      22 + MediaQuery.textScalerOf(context).scale(15) * 1.3;

  List<Widget> get _chips {
    if (desk.unconnected || dictating) return const [];
    final title = desk.bookTitle;
    final book = desk.chat.thread?['book'] as String? ?? desk.chat.book?.id;
    final showBook =
        title != null && (desk.focus.hasFocus || desk.attachments.isNotEmpty);
    return [
      for (final item in desk.attachments)
        if (!_quotes.contains(item))
          AttachmentChip(
            item,
            desk.session,
            key: ObjectKey(item),
            remove: () => desk.detach(item),
          ),
      if (showBook)
        ContextChip(
          key: const ValueKey('book'),
          title: title,
          scope: switch (desk.chapter) {
            final chapter? => context.words.composerUpTo(chapter),
            null when desk.chat.partway => context.words.composerUpToHere,
            null => null,
          },
          leading: book == null ? null : CoverThumb(desk.session, book, 26),
          remove: desk.answering ? null : () => desk.useBook(null),
        ),
    ];
  }

  Future<void> dictate() async {
    Haptics.press();
    widget.panel.value = ComposerPanel.none;
    dictating = true;
    _refresh();
    await speech.start(() {
      if (mounted && dictating) unawaited(finishDictation());
    });
  }

  Future<void> finishDictation() async {
    if (!dictating) return;
    final heard = await speech.finish();
    if (!mounted) return;
    dictating = false;
    _refresh();
    if (heard.trim().isNotEmpty) desk.write(heard.trim());
  }

  void cancelDictation() {
    speech.cancel();
    dictating = false;
    _refresh();
  }

  bool get _enterSends =>
      !heldScreen() &&
      (displayOf(context).roomy || LeaveTalk.of(context) != null);

  void _escape() {
    desk.turnAway();
    LeaveTalk.of(context)?.call();
  }

  void _enter() {
    if (!desk.draft.value.composing.isValid) _send();
  }

  void _send() {
    if (!desk.hasDraft || desk.offline || pastLongest(desk.draft.text)) return;
    Haptics.press();
    if (widget.live case final live?
        when live.active && desk.attachments.isEmpty) {
      live.type(desk.draft.text.trim());
      desk.clear();
      return;
    }
    unawaited(desk.send());
  }

  void _aim({bool building = false}) {
    final next = _target(context);
    final last = to;
    if (last != null && next.same(last)) return;
    from = last == null ? next : shape;
    to = next;
    _quiet = building;
    if (last == null || MediaQuery.disableAnimationsOf(context)) {
      settle.value = 1;
    } else {
      settle
        ..duration = const Duration(milliseconds: 260)
        ..forward(from: 0);
    }
    _quiet = false;
    if (building) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _report();
      });
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _aim(building: true);
  }

  @override
  void didUpdateWidget(Composer oldWidget) {
    super.didUpdateWidget(oldWidget);
    _aim(building: true);
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: settle,
    builder: (context, _) => _layout(context, shape),
  );

  Widget _layout(BuildContext context, ComposerShape now) {
    if (desk.unconnected) return _connect(context, now);
    final line = _style(context).fontSize! * 1.3;
    final scaled = MediaQuery.textScalerOf(context).scale(line);
    final rest = (now.row - scaled) / 2;
    return SizedBox(
      width: widget.width,
      height: now.height,
      child: Stack(
        children: [
          if (now.extras > 0)
            Positioned(
              key: const ValueKey('extras'),
              top: 0,
              left: 0,
              right: 0,
              height: now.extras,
              child: SingleChildScrollView(
                physics: const NeverScrollableScrollPhysics(),
                child: _extras(context),
              ),
            ),
          PositionedDirectional(
            key: const ValueKey('field'),
            start: lerpDouble(46, 18, now.split),
            end: lerpDouble(now.trailing, long ? 44 : 18, now.split),
            bottom: lerpDouble(rest, now.row + 1, now.split),
            height: now.field,
            child: IgnorePointer(
              ignoring: dictating,
              child: AnimatedOpacity(
                opacity: dictating ? 0 : 1,
                duration: motion(context, 140),
                child: _field(context),
              ),
            ),
          ),
          if (long)
            PositionedDirectional(
              key: const ValueKey('taller'),
              top: now.extras,
              end: 0,
              child: _icon(
                tall
                    ? context.words.composerShorter
                    : context.words.composerTaller,
                tall ? Icons.fullscreen_exit : Icons.open_in_full,
                () {
                  tall = !tall;
                  _refresh();
                },
              ),
            ),
          Positioned(
            key: const ValueKey('controls'),
            left: 0,
            right: 0,
            bottom: 0,
            height: now.row,
            child: AnimatedSwitcher(
              duration: motion(context, 200),
              child: dictating ? _dictation(context) : _buttons(context),
            ),
          ),
        ],
      ),
    );
  }

  Widget _connect(BuildContext context, ComposerShape now) {
    final talk = (widget.live?.ready ?? false) ? widget.talk : null;
    return Row(
      children: [
        Expanded(
          child: Press(
            context.words.composerConnect,
            () => unawaited(desk.connect()),
            SizedBox(
              height: now.height,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 18),
                child: Row(
                  children: [
                    Expanded(
                      child: FitLine(
                        text(
                          context.words.composerConnect,
                          17,
                          weight: FontWeight.w500,
                          tracking: -.2,
                          color: Tones.of(context).ink,
                          lines: 1,
                        ),
                      ),
                    ),
                    if (talk == null)
                      WpGlyph(
                        Icons.chevron_right,
                        size: 18,
                        color: Tones.of(context).secondary,
                      ),
                  ],
                ),
              ),
            ),
            grow: false,
          ),
        ),
        if (talk != null) ...[
          _voice(context, MorphShape.live, () {
            Haptics.set();
            talk();
          }),
          gap(7),
        ],
      ],
    );
  }

  Widget _voice(
    BuildContext context,
    MorphShape shape,
    VoidCallback run, {
    bool enabled = true,
  }) => Listener(
    onPointerDown: shape == MorphShape.live
        ? (_) => widget.live?.getReady()
        : null,
    child: MorphButton(
      shape,
      key: widget.live?.talkButton,
      motion: (widget.live?.active ?? false) ? widget.live!.motion : null,
      enabled: enabled,
      label: switch (shape) {
        MorphShape.live => context.words.composerTalk,
        MorphShape.stop => context.words.composerStop,
        MorphShape.send => context.words.composerSend,
      },
      run: run,
    ),
  );

  Widget _extras(BuildContext context) {
    final chips = _chips;
    final tone = Tones.of(context);
    final words = speech.words.value;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (_waiting)
          Semantics(
            liveRegion: true,
            child: Container(
              height: _queueRow(context),
              padding: const EdgeInsets.symmetric(horizontal: 18),
              alignment: AlignmentDirectional.centerStart,
              child: text(
                context.words.composerOfflineKept,
                15,
                color: muted,
                lines: 1,
              ),
            ),
          ),
        if (_lengthy)
          Container(
            height: _queueRow(context),
            padding: const EdgeInsets.symmetric(horizontal: 18),
            alignment: AlignmentDirectional.centerStart,
            child: MessageLength(desk.draft.text, size: 15),
          ),
        for (final item in desk.queue)
          SizedBox(
            height: _queueRow(context),
            child: Row(
              children: [
                gap(18),
                text(context.words.composerNext, 15, color: muted, lines: 1),
                gap(9),
                Expanded(
                  child: text(
                    item.text.isEmpty
                        ? item.attachments.first.title
                        : item.text,
                    15,
                    lines: 1,
                    tracking: -.1,
                  ),
                ),
                Press(
                  context.words.composerRemove(item.text),
                  () => desk.unqueue(item),
                  SizedBox(
                    width: 44,
                    height: double.infinity,
                    child: Center(
                      child: WpGlyph(
                        Icons.close_rounded,
                        size: 15,
                        color: tone.secondary,
                      ),
                    ),
                  ),
                  grow: false,
                ),
              ],
            ),
          ),
        if (_quotes.isNotEmpty)
          SizedBox(
            height: _quotesShown(context),
            child: SingleChildScrollView(
              reverse: true,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final item in _quotes)
                    QuoteBlock(
                      item,
                      width: widget.settled,
                      remove: () => desk.detach(item),
                    ),
                ],
              ),
            ),
          ),
        if (chips.isNotEmpty)
          SizedBox(
            height: ContextChip.heightOf(context) + 14,
            child: SideFade(
              ListView.separated(
                scrollDirection: Axis.horizontal,
                padding: const EdgeInsets.fromLTRB(10, 10, 10, 4),
                itemCount: chips.length,
                separatorBuilder: (_, _) => gap(6),
                itemBuilder: (_, i) => chips[i],
              ),
            ),
          ),
        if (_refused)
          Semantics(
            liveRegion: true,
            child: Container(
              height: _queueRow(context),
              padding: const EdgeInsets.symmetric(horizontal: 18),
              alignment: AlignmentDirectional.centerStart,
              child: FitLine(
                text(
                  context.words.composerFull(ChatAttachment.most),
                  15,
                  color: muted,
                  lines: 1,
                ),
              ),
            ),
          ),
        if (dictating && words.isNotEmpty)
          Padding(
            padding: const EdgeInsets.fromLTRB(18, 14, 18, 2),
            child: ConstrainedBox(
              constraints: BoxConstraints(
                maxHeight: MediaQuery.textScalerOf(context).scale(17) * 1.3 * 4,
              ),
              child: SingleChildScrollView(
                reverse: true,
                child: Text(words, style: _style(context)),
              ),
            ),
          ),
      ],
    );
  }

  String get _hint {
    if (widget.live case final live? when live.active) {
      return liveStatus(context.words, live);
    }
    if (desk.offline) return context.words.composerOffline;
    if (desk.answering) return context.words.composerAnswering;
    if (desk.chat.messages.isNotEmpty) return context.words.composerFollowUp;
    final title = desk.bookTitle;
    if (title == null) return context.words.composerAskAnything;
    final full = context.words.composerAskAbout(title);
    final painter = TextPainter(
      text: TextSpan(text: full, style: _style(context)),
      textScaler: MediaQuery.textScalerOf(context),
      textDirection: Directionality.of(context),
    )..layout();
    final fits = painter.width <= widget.settled - 46 - _trailing - 4;
    painter.dispose();
    return fits ? full : context.words.composerAskAnything;
  }

  Widget _field(BuildContext context) {
    final tone = Tones.of(context);
    final style = _style(context);
    final faint = style.copyWith(color: hintInk(context));
    final (hint, whole) = WholeLabel.of(context, _hint, faint);
    return Semantics(
      key: ValueKey(desk.moved.value),
      container: true,
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.enter, meta: true): _send,
          const SingleActivator(LogicalKeyboardKey.enter, control: true): _send,
          const SingleActivator(LogicalKeyboardKey.escape): _escape,
          if (_enterSends)
            const SingleActivator(LogicalKeyboardKey.enter): _enter,
        },
        child: TextField(
          controller: desk.draft,
          focusNode: desk.focus,
          onTapOutside: (_) {},
          scrollController: scroll,
          maxLines: null,
          expands: true,
          textAlignVertical: TextAlignVertical.top,
          style: style,
          strutStyle: StrutStyle.fromTextStyle(style, forceStrutHeight: true),
          cursorColor: tone.accent,
          cursorWidth: 2,
          cursorRadius: const Radius.circular(2),
          textCapitalization: TextCapitalization.sentences,
          keyboardType: TextInputType.multiline,
          textInputAction: TextInputAction.newline,
          inputFormatters: [
            TextInputFormatter.withFunction((before, after) {
              final words = pastedInto(before.text, after.text);
              if (words == null) return after;
              if (desk.full) {
                scheduleMicrotask(desk.refuse);
                return after;
              }
              scheduleMicrotask(
                () => desk.attach(ChatAttachment.pasted(words)),
              );
              return before;
            }),
          ],
          decoration: InputDecoration(
            isCollapsed: true,
            filled: false,
            border: InputBorder.none,
            enabledBorder: InputBorder.none,
            focusedBorder: InputBorder.none,
            hintText: hint,
            hint: whole,
            hintMaxLines: 1,
            hintStyle: faint,
          ),
        ),
      ),
    );
  }

  Widget _icon(String label, IconData icon, VoidCallback run) => Press(
    label,
    run,
    SizedBox(
      width: 40,
      height: 44,
      child: Center(
        child: WpGlyph(icon, size: 22, color: Tones.of(context).ink),
      ),
    ),
    grow: false,
  );

  Widget _buttons(BuildContext context) {
    final answering = desk.answering;
    final ready = desk.hasDraft;
    final talking = (widget.live?.ready ?? true) ? widget.talk : null;
    final live = !ready && !answering && talking != null;
    final shape = answering && !ready
        ? MorphShape.stop
        : live
        ? MorphShape.live
        : MorphShape.send;
    final second = answering && ready
        ? 'stop'
        : !answering && (!_hasText || split)
        ? 'mic'
        : 'none';
    return Row(
      key: const ValueKey('buttons'),
      children: [
        gap(4),
        ValueListenableBuilder(
          valueListenable: widget.panel,
          builder: (context, open, _) {
            final adding = open == ComposerPanel.add;
            return Press(
              adding
                  ? context.words.composerCloseAdd
                  : context.words.composerAdd,
              () {
                adding ? Haptics.press() : Haptics.open();
                widget.panel.value = adding
                    ? ComposerPanel.none
                    : ComposerPanel.add;
              },
              SizedBox(
                width: 42,
                height: 44,
                child: Center(
                  child: AnimatedRotation(
                    turns: adding ? .125 : 0,
                    duration: motion(context, 260),
                    curve: Curves.easeOutBack,
                    child: WpGlyph(
                      Icons.add_rounded,
                      size: 24,
                      color: Tones.of(context).ink,
                    ),
                  ),
                ),
              ),
              grow: false,
            );
          },
        ),
        const Spacer(),
        AnimatedSwitcher(
          duration: motion(context, 200),
          transitionBuilder: (child, progress) => FadeTransition(
            opacity: progress,
            child: ScaleTransition(
              scale: Tween<double>(begin: .6, end: 1).animate(progress),
              child: child,
            ),
          ),
          child: switch ((widget.live?.active ?? false) ? '' : second) {
            'mic' => FutureBuilder<bool>(
              key: const ValueKey('mic'),
              future: canDictate,
              builder: (context, able) => able.data == true
                  ? _icon(
                      context.words.composerDictate,
                      Icons.mic_none_rounded,
                      () => unawaited(dictate()),
                    )
                  : const SizedBox(width: 40),
            ),
            'stop' => SizedBox(
              key: const ValueKey('stop'),
              width: 40,
              child: _icon(
                context.words.composerStop,
                Icons.stop_rounded,
                () => unawaited(desk.chat.stop()),
              ),
            ),
            _ => const SizedBox(key: ValueKey('none'), width: 0),
          },
        ),
        gap(3),
        _voice(context, shape, () {
          switch (shape) {
            case MorphShape.live:
              Haptics.set();
              talking?.call();
            case MorphShape.stop:
              Haptics.press();
              unawaited(desk.chat.stop());
            case MorphShape.send:
              _send();
          }
        }, enabled: shape != MorphShape.send || ready && !desk.offline),
        gap(7),
      ],
    );
  }

  Widget _dictation(BuildContext context) => Row(
    key: const ValueKey('dictation'),
    children: [
      gap(4),
      _icon(context.words.composerCancel, Icons.close_rounded, cancelDictation),
      gap(4),
      Expanded(
        child: Semantics(
          label: context.words.composerListening,
          liveRegion: true,
          child: SizedBox(
            height: 40,
            child: LevelBars(level: speech.level, color: Tones.of(context).ink),
          ),
        ),
      ),
      gap(10),
      Press(
        context.words.composerDone,
        () => unawaited(finishDictation()),
        Container(
          width: 36,
          height: 36,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            color: Tones.of(context).ink,
          ),
          child: WpGlyph(
            Icons.check_rounded,
            size: 19,
            color: Tones.of(context).canvas,
          ),
        ),
        grow: false,
      ),
      gap(7),
    ],
  );
}
