import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/helpers.dart';
import '../../domain/helper_suggestion.dart';
import '../../kit.dart';
import '../../ui/answer_card.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../front/parts.dart' show quietOnTint;
import '../i18n/language.dart';
import '../library_session.dart';
import 'page.dart';
import 'parts.dart';
import 'pictures.dart';

class SuggestedChange extends StatefulWidget {
  const SuggestedChange(this.session, this.change, {super.key});
  final LibrarySession session;
  final HelperSuggestion change;

  @override
  State<SuggestedChange> createState() => _SuggestedChangeState();
}

class _SuggestedChangeState extends State<SuggestedChange> {
  Helper? _helper;
  bool _looked = false, _gone = false, _keeping = false;
  int _asked = 0;

  HelperDesk get _desk => widget.session.helpers;

  SuggestionState get _state => _gone
      ? SuggestionState.gone
      : widget.change.stateOf(_helper?.fingerprint);

  @override
  void initState() {
    super.initState();
    _desk.addListener(_refresh);
    unawaited(_look());
  }

  @override
  void didUpdateWidget(SuggestedChange old) {
    super.didUpdateWidget(old);
    if (old.change.helper != widget.change.helper) unawaited(_look());
  }

  @override
  void dispose() {
    _desk.removeListener(_refresh);
    super.dispose();
  }

  void _refresh() {
    if (!_keeping) unawaited(_look());
  }

  Future<void> _look() async {
    final asked = ++_asked;
    Helper? found;
    var gone = false;
    try {
      found = await _desk.page(widget.change.helper);
    } on ApiFailure catch (error) {
      gone = error.status == 404;
    } on Object catch (_) {}
    if (!mounted || asked != _asked) return;
    setState(() {
      _helper = found ?? _helper;
      _gone = gone;
      _looked = true;
    });
  }

  Future<void> _keep() async {
    setState(() => _keeping = true);
    _asked++;
    try {
      final found = await _desk.change(
        widget.change.helper,
        widget.change.edit,
      );
      if (!mounted) return;
      Haptics.set();
      setState(() => _helper = found);
    } on Object catch (error) {
      if (!mounted) return;
      final moved = error is ApiFailure && error.code == 'helper_changed';
      if (!moved) toast(context, helperProblem(context, error));
      await _look();
    } finally {
      if (mounted) setState(() => _keeping = false);
    }
  }

  String get _called => _helper?.name_ ?? widget.change.name;

  Widget _name() {
    final card = _helper?.card;
    return _Name(
      _called,
      HelperPicture(
        widget.session,
        example: widget.change.example,
        books: card?.books ?? const [],
        quote: card?.quote?.text,
      ),
    );
  }

  void _open() => unawaited(
    pushHelper<void>(
      context,
      HelperPage(
        widget.session,
        widget.change.helper,
        widget.session.showBook ?? (_) {},
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final change = widget.change;
    final state = _state;
    return SelectionContainer.disabled(
      child: Semantics(
        container: true,
        explicitChildNodes: true,
        child: AnswerCard(
          label: '',
          plain: '',
          foot: _foot(context, state),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (state == SuggestionState.gone)
                _name()
              else
                Press(
                  context.words.helpersOpenPage(_called),
                  _open,
                  _name(),
                  radius: UiCorner.cell,
                  grow: false,
                ),
              gap(18),
              SuggestedWords(change, kept: state == SuggestionState.kept),
            ],
          ),
        ),
      ),
    );
  }

  Widget _foot(BuildContext context, SuggestionState state) {
    final words = context.words;
    final next = _helper?.next;
    return Semantics(
      liveRegion: _looked,
      child: switch (state) {
        SuggestionState.open => HelperButton(
          words.helpersKeepChange,
          _looked ? () => unawaited(_keep()) : null,
          busy: _keeping,
        ),
        SuggestionState.kept => _Note(
          next == null
              ? words.helpersKept
              : '${words.helpersKept}. ${words.helpersNext(next)}',
          done: true,
        ),
        SuggestionState.moved => _Note(words.helpersMoved),
        SuggestionState.gone => _Note(words.helpersGone),
      },
    );
  }
}

class _Name extends StatelessWidget {
  const _Name(this.name, this.picture);
  final String name;
  final HelperPicture picture;

  @override
  Widget build(BuildContext context) => Row(
    spacing: 12,
    children: [
      HelperTile(picture, 58, radius: UiCorner.small),
      Expanded(
        child: text(
          name,
          PhoneText.body.size,
          weight: FontWeight.w600,
          tracking: -.4,
        ),
      ),
    ],
  );
}

class _Note extends StatelessWidget {
  const _Note(this.words, {this.done = false});
  final String words;
  final bool done;

  @override
  Widget build(BuildContext context) => Row(
    spacing: 8,
    children: [
      if (done) WpGlyph(Icons.check, size: 20, color: Tones.of(context).accent),
      Expanded(
        child: text(
          words,
          PhoneText.second.size,
          height: 1.35,
          tracking: -.2,
          color: quietOnTint(context),
        ),
      ),
    ],
  );
}

class SuggestedWords extends StatelessWidget {
  const SuggestedWords(
    this.change, {
    this.kept = false,
    this.size = 20,
    this.small = 16,
    super.key,
  });
  final HelperSuggestion change;
  final bool kept;
  final double size, small;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 14,
    children: [
      if (!kept) _said(context, context.words.helpersNow, change.now, true),
      _said(context, context.words.helpersThen, change.then, false),
    ],
  );

  Widget _said(
    BuildContext context,
    String when,
    List<List<SaidWord>> sentences,
    bool before,
  ) {
    final tone = Tones.of(context);
    final said = [
      for (final sentence in sentences)
        sentence.map((word) => word.text).join(),
    ].join(' ');
    return Semantics(
      container: true,
      label: kept ? said : '$when: $said',
      child: ExcludeSemantics(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 4,
          children: [
            if (!kept)
              text(
                when,
                before ? small - 1 : small,
                tracking: -.1,
                color: quietOnTint(context),
              ),
            for (final sentence in sentences)
              Text.rich(
                TextSpan(
                  style: type(
                    before ? small : size,
                    weight: before ? FontWeight.w400 : FontWeight.w600,
                    height: 1.36,
                    tracking: before ? -.2 : -.35,
                    color: before ? quietOnTint(context) : tone.ink,
                  ),
                  children: [
                    for (final word in sentence)
                      TextSpan(
                        text: word.text,
                        style: word.changed && !before
                            ? TextStyle(color: tone.accent)
                            : null,
                      ),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class CouchSuggested extends StatelessWidget {
  const CouchSuggested(this.session, this.change, {super.key});
  final LibrarySession session;
  final HelperSuggestion change;

  static const _name = 31.0, _small = 24.0;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 20,
    children: [
      Row(
        spacing: 20,
        children: [
          HelperTile(
            HelperPicture(session, example: change.example, books: const []),
            96,
            radius: UiCorner.card,
          ),
          Expanded(
            child: text(change.name, _name, weight: FontWeight.w600, lines: 2),
          ),
        ],
      ),
      SuggestedWords(change, size: _name, small: _small + 1),
      text(
        context.words.helpersKeepOnPhone,
        _small,
        color: quietOnTint(context),
      ),
    ],
  );
}
