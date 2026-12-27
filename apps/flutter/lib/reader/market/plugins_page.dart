import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart';
import '../../ui/wp_glyph.dart';
import '../admin/agent_downloads.dart';
import '../admin/common.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'custom_plugins_page.dart';
import 'item_page.dart';
import 'live.dart';
import 'parts.dart';
import 'plugin_shelves.dart';
import 'updates_page.dart';

class PluginsPage extends StatelessWidget {
  const PluginsPage(this.api, {this.custom = true, super.key});
  final Api api;
  final bool custom;

  @override
  Widget build(BuildContext context) => MarketPage(context.words.marketTitle, [
    PluginsBody(api, custom: custom),
  ], pictured: true);
}

typedef _Shown = ({Marketplace shop, PluginUpdates? updates});

class PluginsBody extends StatelessWidget {
  const PluginsBody(this.api, {this.custom = true, super.key});
  final Api api;
  final bool custom;

  PluginShop get shop => PluginShop(api);
  PluginPowers get powers => api.powers;

  Future<_Shown> _load() async {
    final (found, updates) = await (
      shop.browse(),
      powers.install
          ? shop.updates().then<PluginUpdates?>((found) => found)
          : Future<PluginUpdates?>.value(),
    ).wait;
    return (shop: found, updates: updates);
  }

  Future<void> _open(
    BuildContext context,
    LiveState<_Shown> live,
    Widget page,
  ) async {
    await openPreference<void>(context, page);
    await live.reload();
  }

  @override
  Widget build(BuildContext context) => Live<_Shown>(
    load: _load,
    busy: (shown) =>
        MarketplaceShelves(shown.shop).busy ||
        (shown.updates != null && UpdateShelves(shown.updates!).busy),
    builder: (context, shown, live) {
      final w = context.words;
      final shelves = MarketplaceShelves(shown.shop, powers: powers);
      final large = largeText(context);
      Widget row(MarketplaceItem item, {bool summary = true}) => MarketRow(
        item,
        () => unawaited(_open(context, live, PluginItemPage(shop, item))),
        powers: powers,
        summary: summary,
      );
      final updates = shown.updates;
      final count = updates == null ? 0 : UpdateShelves(updates).count;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (displayOf(context).mobile)
            PluginShelves(
              shelves,
              updates,
              powers: powers,
              open: (item) =>
                  unawaited(_open(context, live, PluginItemPage(shop, item))),
              openUpdates: () =>
                  unawaited(_open(context, live, PluginUpdatesPage(shop))),
            )
          else ...[
            if (updates != null)
              PhoneGroup([
                PhoneRow(
                  w.marketUpdates,
                  leading: large
                      ? null
                      : const PreferenceIcon('activity', Icons.restore),
                  value: count > 0
                      ? w.marketUpdatesReady('$count')
                      : updates.automatic
                      ? null
                      : w.marketUpToDate,
                  subtitle: count == 0 && updates.automatic
                      ? w.marketKept
                      : null,
                  onTap: () =>
                      unawaited(_open(context, live, PluginUpdatesPage(shop))),
                ),
              ]),
            if (shelves.missing.isNotEmpty)
              PhoneGroup(
                [for (final item in shelves.missing) row(item)],
                title: w.marketMissing,
                indent: large ? 20 : 74,
              ),
            if (shelves.installed.isNotEmpty)
              PhoneGroup(
                [
                  for (final item in shelves.installed)
                    row(item, summary: false),
                ],
                title: w.marketInstalledTitle,
                indent: large ? 20 : 74,
              )
            else if (!powers.browse)
              PhoneGroup([
                PhoneRow(w.marketNone),
              ], title: w.marketInstalledTitle),
            for (final entry in shelves.categories.entries)
              PhoneGroup(
                [for (final item in entry.value) row(item)],
                title: categoryName(w, entry.key),
                indent: large ? 20 : 74,
              ),
          ],
          for (final source in shown.shop.unread)
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 20),
              child: text(
                w.marketUnread(source.label),
                PhoneType.note,
                color: muted,
              ),
            ),
          if (!powers.browse)
            PhoneGroup([
              PhoneRow(
                w.marketStoreOpen,
                disclosure: false,
                trailing: WpGlyph(
                  Icons.open_in_new,
                  size: 20,
                  color: Tones.of(context).accent,
                ),
                onTap: () =>
                    unawaited(openTerms(context, shop.webPage.toString())),
              ),
            ], footer: w.marketStore)
          else if (custom)
            PhoneGroup([
              PhoneRow(
                w.marketCustom,
                leading: large
                    ? null
                    : const PreferenceIcon('plugins', Icons.extension_outlined),
                subtitle: w.marketCustomHelp,
                onTap: () =>
                    unawaited(_open(context, live, CustomPluginsPage(api))),
              ),
            ]),
        ],
      );
    },
  );
}
