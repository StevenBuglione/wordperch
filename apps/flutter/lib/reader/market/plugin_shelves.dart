import 'package:material_ui/material_ui.dart';

import '../../domain/marketplace.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../perch/look.dart';
import '../server/gifts.dart';
import '../server/home_card.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import '../server/settings_list.dart';
import 'parts.dart';

Gift giftOf(MarketplaceItem item) => switch (item.category) {
  MarketplaceCategory.ai => Gift.ask,
  MarketplaceCategory.voices => Gift.voice,
  MarketplaceCategory.libraries => Gift.books,
  MarketplaceCategory.bookDetails => Gift.details,
  MarketplaceCategory.other => item.icon == 'music' ? Gift.music : Gift.parcel,
};

class PluginCard extends StatelessWidget {
  const PluginCard(this.installed, {super.key});
  final List<MarketplaceItem> installed;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final gifts = [
      for (final item in installed.take(GiftsKept.most)) giftOf(item),
    ];
    return LedgeCard(
      HomeMoment.clock,
      art: GiftsKept(perchPalette(context).dark, gifts),
      scale: 2,
      picture: w.serverGiftsPicture,
      words: CardWords(
        w.serverPluginsCount(installed.length, '${installed.length}'),
      ),
    );
  }
}

class PluginShelves extends StatelessWidget {
  const PluginShelves(
    this.shelves,
    this.updates, {
    required this.powers,
    required this.open,
    required this.openUpdates,
    super.key,
  });
  final MarketplaceShelves shelves;
  final PluginUpdates? updates;
  final PluginPowers powers;
  final ValueChanged<MarketplaceItem> open;
  final VoidCallback openUpdates;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    Widget line(MarketplaceItem item, {bool summary = true}) =>
        PluginLine(item, () => open(item), powers: powers, summary: summary);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (shelves.installed.isNotEmpty) PluginCard(shelves.installed),
        if (updates case final updates?) _updates(w, updates),
        if (shelves.missing.isNotEmpty)
          SettingsGroup(title: w.marketMissing, [
            for (final item in shelves.missing) line(item),
          ]),
        if (shelves.installed.isNotEmpty)
          SettingsGroup(title: w.marketInstalledTitle, [
            for (final item in shelves.installed) line(item, summary: false),
          ])
        else if (!powers.browse)
          SettingsGroup(title: w.marketInstalledTitle, [
            SettingsLine(w.marketNone),
          ]),
        for (final entry in shelves.categories.entries)
          SettingsGroup(title: categoryName(w, entry.key), [
            for (final item in entry.value) line(item),
          ]),
      ],
    );
  }

  Widget _updates(ReaderStrings w, PluginUpdates updates) {
    final count = UpdateShelves(updates).count;
    return SettingsGroup([
      SettingsLine(
        w.marketUpdates,
        leading: const LiveTile(ServerPlace.updates),
        value: count > 0 ? w.marketUpdatesReady('$count') : w.updateNone,
        detail: count == 0 && updates.automatic ? w.marketKept : null,
        open: openUpdates,
      ),
    ]);
  }
}

class PluginLine extends StatelessWidget {
  const PluginLine(
    this.item,
    this.open, {
    required this.powers,
    this.summary = true,
    super.key,
  });
  final MarketplaceItem item;
  final VoidCallback open;
  final PluginPowers powers;
  final bool summary;

  @override
  Widget build(BuildContext context) {
    final said = MarketSaid.of(context, item, powers, summary: summary);
    final aside = said.aside;
    return SettingsLine(
      item.name_,
      leading: MarketIcon(item.icon, side: ListMeasure.tile),
      detail: said.about,
      open: open,
      trailing: switch (said.label) {
        final label? => MarketCapsule(
          label,
          open,
          about: item.name_,
          fill: Tones.of(context).ink.withValues(alpha: .1),
        ),
        null when aside != null => ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 112),
          child: Text(
            aside,
            textAlign: TextAlign.end,
            style: type(
              15,
              tracking: -.15,
              color: stateColor(context, item.state),
            ),
          ),
        ),
        null => null,
      },
    );
  }
}
