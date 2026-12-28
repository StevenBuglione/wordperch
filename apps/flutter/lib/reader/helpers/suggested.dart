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

mixin KeepsSuggestion<T extends StatefulWidget> on State<T> {
  Helper? helper;
  bool looked = false, keeping = false, _gone = false;
  int _asked = 0;

  LibrarySession get session;
  HelperSuggestion get change;

  HelperDesk get _desk => session.helpers;

  SuggestionState get state =>
      _gone ? SuggestionState.gone : change.stateOf(helper?.fingerprint);

  String get called => helper?.name_ ?? change.name;

  @override
  void initState() {
    super.initState();
    _desk.addListener(_refresh);
    unawaited(look());
  }

  @override
  void dispose() {
    _desk.removeListener(_refresh);
    super.dispose();
  }

  void _refresh() {
    if (!keeping) unawaited(look());
  }

  Future<void> look() async {
    final asked = ++_asked;
    Helper? found;
    var gone = false;
    try {
      found = await _desk.page(change.helper);
    } on ApiFailure catch (error) {
      gone = error.status == 404;
    } on Object catch (_) {}
    if (!mounted || asked != _asked) return;
    setState(() {
      helper = found ?? helper;
      _gone = gone;
      looked = true;
    });
  }

  Future<void> keep() async {
    setState(() => keeping = true);
    _asked++;
    try {
      final found = await _desk.change(change.helper, change.edit);
      if (!mounted) return;
      Haptics.set();
      setState(() => helper = found);
    } on Object catch (error) {
      if (!mounted) return;
      final moved = error is ApiFailure && error.code == 'helper_changed';
      if (!moved) toast(context, helperProblem(context, error));
      await look();
    } finally {
      if (mounted) setState(() => keeping = false);
    }
  }

  SuggestedName named(double size) {
    final card = helper?.card;
    return SuggestedName(
      called,
      HelperPicture(
        session,
        example: change.example,
        books: card?.books ?? const [],
        quote: card?.quote?.text,
      ),
      size: size,
    );
  }

  Widget? outcome(BuildContext context) {
    final words = context.words;
    final next = helper?.next;
    return switch (state) {
      SuggestionState.open => null,
      SuggestionState.kept => SuggestedNote(
        next == null
            ? words.helpersKept
            : '${words.helpersKept}. ${words.helpersNext(words.midway(next))}',
        done: true,
      ),
      SuggestionState.moved => SuggestedNote(words.helpersMoved),
      SuggestionState.gone => SuggestedNote(words.helpersGone),
    };
  }
}

class SuggestedChange extends StatefulWidget {
  const SuggestedChange(this.session, this.change, {super.key});
  final LibrarySession session;
  final HelperSuggestion change;

  @override
  State<SuggestedChange> createState() => _SuggestedChangeState();
}

class _SuggestedChangeState extends State<SuggestedChange>
    with KeepsSuggestion {
  @override
  LibrarySession get session => widget.session;
  @override
  HelperSuggestion get change => widget.change;

  @override
  void didUpdateWidget(SuggestedChange old) {
    super.didUpdateWidget(old);
    if (old.change.helper != change.helper) unawaited(look());
  }

  void _open() => unawaited(
    pushHelper<void>(
      context,
      HelperPage(session, change.helper, session.showBook ?? (_) {}),
    ),
  );

  @override
  Widget build(BuildContext context) {
    return SelectionContainer.disabled(
      child: Semantics(
        container: true,
        explicitChildNodes: true,
        child: AnswerCard(
          label: '',
          plain: '',
          foot: Semantics(
            liveRegion: looked,
            child:
                outcome(context) ??
                HelperButton(
                  context.words.helpersKeepChange,
                  looked ? () => unawaited(keep()) : null,
                  busy: keeping,
                ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (state == SuggestionState.gone)
                named(58)
              else
                Press(
                  context.words.helpersOpenPage(called),
                  _open,
                  named(58),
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
}

class SuggestedName extends StatelessWidget {
  const SuggestedName(this.name, this.picture, {this.size = 58, super.key});
  final double size;
  final String name;
  final HelperPicture picture;

  @override
  Widget build(BuildContext context) => Row(
    spacing: 12,
    children: [
      HelperTile(picture, size, radius: UiCorner.small),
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

class SuggestedNote extends StatelessWidget {
  const SuggestedNote(this.words, {this.done = false, super.key});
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
