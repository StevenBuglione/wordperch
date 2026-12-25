import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/tidy_up.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../market/live.dart';
import '../market/parts.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'library_words.dart';
import 'phone_style.dart';
import 'tidy_choice.dart';
import 'tidy_words.dart';

class TidyUpRow extends StatefulWidget {
  const TidyUpRow(this.api, {super.key});
  final Api api;

  @override
  State<TidyUpRow> createState() => _TidyUpRowState();
}

class _TidyUpRowState extends State<TidyUpRow> with KeepsFresh<TidyUpRow> {
  AdminTidy? _found;

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() async {
    try {
      final found = await TidyDesk(widget.api).load();
      if (mounted) setState(() => _found = found);
    } on Object catch (_) {}
  }

  Future<void> _open() async {
    await openPreference<void>(context, TidyUpPage(widget.api));
    await look();
  }

  @override
  Widget build(BuildContext context) => switch (_found) {
    final found? when !found.empty => SettingsGroup([
      SettingsLine(
        context.words.tidyTitle,
        value: found.suggestions.isEmpty
            ? null
            : shownNumber(context, found.suggestions.length),
        leading: const PlainTile(WpSymbol.cards, Color(0xff5856d6)),
        open: _open,
      ),
    ]),
    _ => const SizedBox.shrink(),
  };
}

class TidyUpPage extends StatelessWidget {
  const TidyUpPage(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) {
    final desk = TidyDesk(api);
    return PhoneOwnerStyle(
      child: PhoneSettingsPage(context.words.tidyTitle, rides: true, [
        Live<AdminTidy>(
          load: desk.load,
          builder: (context, found, live) => _Found(desk, found, live),
        ),
      ]),
    );
  }
}

class _Found extends StatelessWidget {
  const _Found(this.desk, this.found, this.live);
  final TidyDesk desk;
  final AdminTidy found;
  final LiveState<AdminTidy> live;

  void _change(BuildContext context, Future<AdminTidy> Function() work) {
    final changed = context.words.tidyChanged;
    unawaited(
      live.change(() async {
        try {
          return await work();
        } on ApiFailure catch (failure) {
          if (!TidyDesk.outOfDate(failure)) rethrow;
          if (context.mounted) toast(context, changed);
          return desk.load();
        }
      }),
    );
  }

  Future<void> _ask(BuildContext context, TidySuggestion one) async {
    final decision = await openPreference<TidyDecision>(
      context,
      TidyChoicePage(one),
    );
    if (decision == null || !context.mounted) return;
    _change(context, () => desk.decide(decision));
  }

  Future<void> _joinAll(BuildContext context, List<TidySuggestion> all) async {
    final w = context.words;
    if (all.length > 1 &&
        !await confirm(
          context,
          w.tidyJoinAllAsk(shownNumber(context, all.length)),
          w.tidyJoinAllNote,
          w.tidyJoin,
        )) {
      return;
    }
    if (context.mounted) _change(context, () => desk.joinAll(all));
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final spelled = found.onlySpelling;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (found.suggestions.isEmpty)
          SettingsGroup(indent: ListMeasure.start, [
            SettingsLine(w.tidyNothing, detail: w.tidyNothingNote),
          ])
        else
          TidyAside(w.tidyIntro),
        if (spelled.isNotEmpty)
          _Some(
            title: w.tidyOnlySpelling,
            [for (final one in spelled) _line(context, one)],
            action: ListAction(
              w.tidyJoinAll(
                spelled.length,
                spelled.length == 1
                    ? spelled.single.kept.name_
                    : shownNumber(context, spelled.length),
              ),
              Icons.check,
              live.changing
                  ? null
                  : () => unawaited(_joinAll(context, spelled)),
            ),
          ),
        for (final about in TidyAbout.values)
          if (found.toLookAt(about) case final some when some.isNotEmpty)
            _Some(title: tidyAsk(w, about), [
              for (final one in some) _line(context, one),
            ]),
        if (found.done.isNotEmpty)
          _Some(title: w.tidyDone, [
            for (final step in found.done) _step(context, step),
          ]),
      ],
    );
  }

  Widget _line(BuildContext context, TidySuggestion one) {
    final w = context.words;
    return SettingsLine(
      one.onlySpelling ? one.kept.name_ : tidyNames(w, one),
      detail: one.onlySpelling ? tidyAlso(w, one) : tidyWhy(w, one),
      leading: tidyTile(one.about),
      open: live.changing ? null : () => unawaited(_ask(context, one)),
    );
  }

  Widget _step(BuildContext context, TidyStep step) => SettingsLine(
    step.name_,
    detail: tidyStep(context.words, step),
    leading: tidyTile(step.about),
    trailing: MarketCapsule(
      context.words.tidyUndo,
      live.changing ? null : () => _change(context, () => desk.undo(step)),
      about: step.name_,
      fill: Tones.of(context).ink.withValues(alpha: .1),
    ),
  );
}

class _Some extends StatefulWidget {
  const _Some(this.lines, {required this.title, this.action});
  final List<Widget> lines;
  final String title;
  final Widget? action;

  @override
  State<_Some> createState() => _SomeState();
}

class _SomeState extends State<_Some> {
  static const _few = 6;
  bool _all = false;

  @override
  Widget build(BuildContext context) {
    final lines = widget.lines;
    final whole = _all || lines.length <= _few + 1;
    return SettingsGroup(title: widget.title, [
      ...whole ? lines : lines.take(_few),
      if (!whole)
        ListAction(
          context.words.tidyShowAll(shownNumber(context, lines.length)),
          Icons.expand_more,
          () => setState(() => _all = true),
        ),
      ?widget.action,
    ]);
  }
}
