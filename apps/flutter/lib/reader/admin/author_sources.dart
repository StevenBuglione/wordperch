import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/author_sources.dart';
import '../../data/marketplace.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../market/item_page.dart';
import '../market/live.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'library_words.dart';
import 'phone_style.dart';

const _tile = PlainTile(WpSymbol.person, Color(0xff9b50ed));

class AuthorSourcesRow extends StatefulWidget {
  const AuthorSourcesRow(this.api, {super.key});
  final Api api;

  @override
  State<AuthorSourcesRow> createState() => _AuthorSourcesRowState();
}

class _AuthorSourcesRowState extends State<AuthorSourcesRow>
    with KeepsFresh<AuthorSourcesRow> {
  bool? _on;
  bool _missing = false;

  @override
  void initState() {
    super.initState();
    unawaited(look());
  }

  @override
  Future<void> look() async {
    try {
      final found = await AuthorLookups(widget.api).load();
      if (mounted) setState(() => _on = found.on);
    } on Object catch (_) {
      if (mounted) setState(() => _missing = true);
    }
  }

  Future<void> _open() async {
    await openPreference<void>(context, AuthorSourcesPage(widget.api));
    await look();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final on = _on;
    if (on == null && _missing) return const SizedBox.shrink();
    return SettingsGroup([
      SettingsLine(
        w.authorSourcesTitle,
        value: switch (on) {
          null => null,
          true => w.commonOn,
          false => w.commonOff,
        },
        leading: _tile,
        open: _open,
      ),
    ]);
  }
}

class AuthorSourcesPage extends StatelessWidget {
  const AuthorSourcesPage(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) {
    final lookups = AuthorLookups(api);
    return PhoneOwnerStyle(
      child:
          PhoneSettingsPage(context.words.authorSourcesTitle, pictured: true, [
            Live<AuthorSources>(
              load: lookups.load,
              busy: (sources) => sources.busy,
              builder: (context, sources, live) =>
                  _Sources(lookups, sources, live),
            ),
          ]),
    );
  }
}

class _Sources extends StatelessWidget {
  const _Sources(this.lookups, this.sources, this.live);
  final AuthorLookups lookups;
  final AuthorSources sources;
  final LiveState<AuthorSources> live;

  void _choose(bool on) =>
      unawaited(live.change(() => lookups.choose(sources, on: on)));

  Future<void> _openPlugin(BuildContext context, MarketplaceItem item) async {
    await openPreference<void>(context, PluginItemPage(lookups.shop, item));
    await live.reload();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final powers = lookups.api.powers;
    final possible = sources.on || sources.startable(powers).isNotEmpty;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SettingsGroup(footer: '${w.authorSourcesNote} ${w.addingPrivateSent}', [
          SettingsSwitch(
            w.authorSourcesSwitch,
            live.changing || !possible ? null : _choose,
            on: sources.on,
            leading: _tile,
          ),
        ]),
        if (sources.on) _progress(context),
        if (sources.all.isNotEmpty)
          SettingsGroup(
            title: w.authorSourcesWhere,
            indent: ListMeasure.start,
            [for (final source in sources.all) ..._source(context, source)],
          ),
      ],
    );
  }

  Widget _progress(BuildContext context) {
    final w = context.words, progress = sources.progress;
    return SettingsGroup(
      footer: progress.waiting > 0 ? w.authorSourcesSlow : null,
      indent: ListMeasure.start,
      [
        SettingsLine(
          w.authorSourcesFound,
          value: w.authorSourcesOf(
            shownNumber(context, progress.found),
            shownNumber(context, progress.total),
          ),
        ),
        if (progress.waiting > 0)
          SettingsLine(
            w.authorSourcesWaiting,
            value: shownNumber(context, progress.waiting),
          ),
      ],
    );
  }

  List<Widget> _source(BuildContext context, AuthorSource source) {
    final w = context.words, item = source.item;
    final stuck = source.stuck(lookups.api.powers);
    return [
      SettingsLine(
        source.name,
        value: sources.on ? (source.on ? w.commonOn : w.commonOff) : null,
        detail: [...source.hosts, if (stuck) ?item?.problem].join('\n'),
      ),
      if (stuck && item != null)
        _step(w.carePluginOpen, () => unawaited(_openPlugin(context, item)))
      else if (sources.on && !source.on)
        _step(
          w.authorSourcesAlso(source.name),
          live.changing ? null : () => _choose(true),
        ),
    ];
  }

  Widget _step(String words, VoidCallback? run) =>
      ListSteps(start: ListMeasure.start, [(words: words, run: run)]);
}
