import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart';
import '../../ui/leave_page.dart';
import '../../ui/wp_glyph.dart';
import '../admin/agent_downloads.dart';
import '../admin/common.dart';
import '../admin/fixed_sheet.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'item_page.dart';
import 'parts.dart';

const kavitaPlugin = 'wordperch-kavita';

String partState(ReaderStrings w, PluginNeed need) => switch (need.state) {
  MarketplaceState.get => w.partMissing(need.name_),
  MarketplaceState.off => w.partOff(need.name_),
  _ => w.partStopped(need.name_),
};

Future<bool> addPart(BuildContext context, Api api, PluginNeed? need) async {
  if (need == null) return true;
  return await showFixedSheet<bool>(
        context,
        PartSheet(PluginShop(api), need),
      ) ??
      false;
}

Future<bool> addPartById(BuildContext context, Api api, String id) async {
  final found = await PluginShop(api).browse();
  final item = found.items.where((item) => item.id == id).firstOrNull;
  if (item == null || item.runs || !context.mounted) return item != null;
  return addPart(
    context,
    api,
    PluginNeed(
      id: id,
      name_: item.name_,
      state: item.state,
      problem: item.problem,
    ),
  );
}

class PartSheet extends StatefulWidget {
  const PartSheet(this.shop, this.need, {super.key});
  final PluginShop shop;
  final PluginNeed need;

  @override
  State<PartSheet> createState() => _PartSheetState();
}

class _PartSheetState extends State<PartSheet> {
  static const _pause = Duration(seconds: 1);

  MarketplaceItem? _item;
  Retold? _failureSaid;
  String? get _failure => _failureSaid?.call(shownWords);
  bool _busy = false;

  PluginShop get shop => widget.shop;
  bool get _off => (_item?.state ?? widget.need.state) == MarketplaceState.off;
  bool get _elsewhere => _installs && !shop.powers.install;
  bool get _installs => _item?.next.installs ?? widget.need.missing;

  @override
  void initState() {
    super.initState();
    unawaited(_during(_look));
  }

  Future<MarketplaceItem> _look() async {
    final found = await shop.browse();
    return found.items.firstWhere((item) => item.id == widget.need.id);
  }

  Future<void> _during(Future<MarketplaceItem> Function() work) async {
    setState(() {
      _busy = true;
      _failureSaid = null;
    });
    try {
      final item = await work();
      if (mounted) setState(() => _item = item);
    } on StateError {
      if (mounted) setState(() => _failureSaid = (w) => w.partNowhere);
    } on Object catch (e) {
      if (mounted) setState(() => _failureSaid = (_) => humanError(e));
    }
    if (mounted) setState(() => _busy = false);
  }

  Future<void> _start() async {
    await _during(() async {
      if (_off) {
        await shop.api.call(
          Operation.adminPluginEnable,
          path: {'id': widget.need.id},
        );
      } else {
        await shop.get(_item!);
      }
      var item = await _look();
      while (item.isInstalling && mounted) {
        await Future<void>.delayed(_pause);
        item = await _look();
      }
      return item;
    });
    if (mounted && (_item?.runs ?? false)) leavePage(context, true);
  }

  Future<void> _open() async {
    final item = _item;
    if (item == null) return;
    await openPreference<void>(context, PluginItemPage(shop, item));
    if (!mounted) return;
    await _during(_look);
    if (mounted && (_item?.runs ?? false)) leavePage(context, true);
  }

  SheetChoice _main(ReaderStrings w) {
    if (_off) {
      return (label: w.partTurnOn, run: () => unawaited(_start()));
    }
    if (_elsewhere) {
      return (
        label: w.marketStoreOpen,
        run: () => unawaited(openTerms(context, shop.webPage.toString())),
      );
    }
    if (_installs) {
      return (
        label: w.partInstall,
        run: _item == null ? null : () => unawaited(_start()),
      );
    }
    return (
      label: w.partOpen,
      run: _item == null ? null : () => unawaited(_open()),
    );
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final name = widget.need.name_;
    final item = _item;
    final problem = _failure ?? item?.problem ?? widget.need.problem;
    return FixedSheet(
      _off
          ? w.partTurnOnTitle(name)
          : _installs && !_elsewhere
          ? w.partInstallTitle(name)
          : partState(w, widget.need),
      [
        gap(12),
        text(
          _off
              ? w.partTurnOnBody
              : _elsewhere
              ? w.marketStore
              : _installs
              ? w.partInstallBody
              : problem ?? w.partOpenBody,
          PhoneType.row,
          tracking: -.12,
          height: 1.35,
        ),
        if (item != null && _installs && !_elsewhere)
          for (final (title, points) in [
            (w.marketSees, item.sees),
            (w.marketAsksNew, item.asks),
          ])
            if (points.isNotEmpty) _Points(title, points),
        if (problem != null && (_off || _installs)) ...[
          gap(18),
          Semantics(
            liveRegion: true,
            child: text(
              problem,
              PhoneType.heading,
              color: stateColor(context, MarketplaceState.failed),
              height: 1.35,
            ),
          ),
        ],
      ],
      busy: _busy,
      main: _main(w),
      second: (label: w.commonCancel, run: () => Navigator.pop(context, false)),
    );
  }
}

class _Points extends StatelessWidget {
  const _Points(this.title, this.points);
  final String title;
  final List<String> points;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 20),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        text(title, PhoneType.row, weight: FontWeight.w600, tracking: -.12),
        for (final point in points)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (!largeText(context)) ...[
                  ExcludeSemantics(
                    child: WpGlyph(
                      Icons.visibility_outlined,
                      size: 20,
                      color: Tones.of(context).accent,
                    ),
                  ),
                  const SizedBox(width: 10),
                ],
                Expanded(
                  child: text(
                    point,
                    PhoneType.heading,
                    color: muted,
                    height: 1.35,
                  ),
                ),
              ],
            ),
          ),
      ],
    ),
  );
}
