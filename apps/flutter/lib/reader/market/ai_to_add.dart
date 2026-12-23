import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/marketplace.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'item_page.dart';
import 'parts.dart';

class AiToAdd extends StatefulWidget {
  const AiToAdd(
    this.api, {
    required this.added,
    this.alone = false,
    this.powers = const PluginPowers(),
    super.key,
  });
  final Api api;
  final void Function({required bool connected}) added;
  final bool alone;
  final PluginPowers powers;

  @override
  State<AiToAdd> createState() => _AiToAddState();
}

class _AiToAddState extends State<AiToAdd> {
  late final shop = PluginShop(widget.api, powers: widget.powers);
  List<MarketplaceItem>? found;
  bool loaded = false;

  @override
  void initState() {
    super.initState();
    unawaited(load());
  }

  Future<void> load() async {
    Marketplace? answer;
    try {
      answer = await shop.browseAsAdmin();
    } on Object catch (_) {}
    if (!mounted) return;
    setState(() {
      loaded = true;
      found = answer == null ? null : aiToAdd(answer);
    });
  }

  Future<void> open(MarketplaceItem item) async {
    final connected = await openPreference<bool>(
      context,
      PluginItemPage(shop, item, connecting: true),
    );
    if (!mounted) return;
    widget.added(connected: connected ?? false);
    await load();
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final offers = found;
    if (!loaded) return const SizedBox.shrink();
    if (offers == null || offers.isEmpty) {
      return widget.alone && offers == null
          ? Padding(
              padding: const EdgeInsets.symmetric(vertical: 24),
              child: Notice(w.marketAskAdmin),
            )
          : const SizedBox.shrink();
    }
    return PhoneGroup(
      [
        for (final item in offers)
          MarketRow(item, () => unawaited(open(item)), powers: widget.powers),
      ],
      title: w.marketAddAi,
      indent: largeText(context) ? 20 : 74,
    );
  }
}
