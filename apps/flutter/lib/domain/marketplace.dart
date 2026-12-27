import '../data/api/models.g.dart';
import 'store_build.dart';

export '../data/api/models.g.dart'
    show
        Marketplace,
        MarketplaceCategory,
        MarketplaceItem,
        MarketplaceProgress,
        MarketplaceState,
        MarketplaceStep,
        MarketplaceStepName,
        MarketplaceStepState,
        PluginChange,
        PluginChangeHow,
        PluginNeed,
        PluginPayer,
        PluginUpdate,
        PluginUpdateFailure,
        PluginUpdateKind,
        PluginUpdates;
export 'store_build.dart';

enum MarketplaceAction {
  get,
  follow,
  retry,
  update,
  approve,
  open;

  bool get installs => switch (this) {
    get || retry || update || approve => true,
    follow || open => false,
  };
}

extension MarketplaceItemFacts on MarketplaceItem {
  bool get isAi => category == MarketplaceCategory.ai;

  bool get isVoiceService => id == 'wordperch-realtime';

  bool get isInstalled =>
      installed != null &&
      (isUpdating || !isInstalling) &&
      state != MarketplaceState.stopped;

  bool get isMissing => missing == true && !isInstalled && !isInstalling;

  bool get needsItsFile => isMissing && state == MarketplaceState.unavailable;

  bool get runs => switch (state) {
    MarketplaceState.installed ||
    MarketplaceState.update ||
    MarketplaceState.needsSettings => installed != null,
    _ => false,
  };

  bool get isInstalling => state == MarketplaceState.installing;

  bool get isUpdating => isInstalling && program?.installed != null;

  bool get ownFile => installed != null && registry == null && !reviewed;

  MarketplaceAction get next => switch (state) {
    MarketplaceState.get => MarketplaceAction.get,
    MarketplaceState.installing => MarketplaceAction.follow,
    MarketplaceState.stopped => MarketplaceAction.retry,
    MarketplaceState.update => MarketplaceAction.update,
    MarketplaceState.needsApproval => MarketplaceAction.approve,
    MarketplaceState.installed ||
    MarketplaceState.needsSettings ||
    MarketplaceState.off ||
    MarketplaceState.failed ||
    MarketplaceState.blocked ||
    MarketplaceState.unavailable => MarketplaceAction.open,
  };

  MarketplaceAction allowed(PluginPowers powers) =>
      next.installs && !powers.install ? MarketplaceAction.open : next;
}

extension PluginNeedFacts on PluginNeed {
  bool get off => state == MarketplaceState.off;
  bool get missing => state == MarketplaceState.get;
}

extension MarketplaceProgressFacts on MarketplaceProgress {
  double? get fraction => switch ((received, total)) {
    (final int got, final int all) when all > 0 => (got / all).clamp(0.0, 1.0),
    _ => null,
  };

  MarketplaceStep? get current => steps
      .where(
        (step) =>
            step.state == MarketplaceStepState.now ||
            step.state == MarketplaceStepState.stopped,
      )
      .firstOrNull;

  bool get downloading =>
      current?.step == MarketplaceStepName.download &&
      current?.state == MarketplaceStepState.now;
}

class MarketplaceShelves {
  MarketplaceShelves(
    Marketplace found, {
    PluginPowers powers = const PluginPowers(),
  }) : installed = [
         for (final item in found.items)
           if (item.isInstalled) item,
       ],
       missing = [
         for (final item in found.items)
           if (item.isMissing) item,
       ],
       categories = {
         if (powers.browse)
           for (final category in MarketplaceCategory.values)
             if (found.items
                     .where(
                       (item) =>
                           item.category == category &&
                           !item.isInstalled &&
                           !item.isMissing,
                     )
                     .toList()
                 case final items when items.isNotEmpty)
               category: items,
       },
       busy = found.items.any((item) => item.isInstalling);
  final List<MarketplaceItem> installed, missing;
  final Map<MarketplaceCategory, List<MarketplaceItem>> categories;
  final bool busy;
}

List<MarketplaceItem> aiToAdd(Marketplace found) => [
  for (final item in found.items)
    if (item.isAi &&
        !item.isInstalled &&
        item.state != MarketplaceState.blocked)
      item,
];

String megabytes(int bytes) {
  final size = bytes / 1000000;
  if (size <= 0) return '0';
  if (size < .1) return '0.1';
  return size < 10 ? size.toStringAsFixed(1) : '${size.floor()}';
}

class UpdateShelves {
  UpdateShelves(PluginUpdates found)
    : waiting = [
        for (final one in found.available)
          if (one.asks.isNotEmpty && !one.later) one,
      ],
      ready = [
        for (final one in found.available)
          if (one.asks.isEmpty) one,
      ],
      putOff = [
        for (final one in found.available)
          if (one.asks.isNotEmpty && one.later) one,
      ],
      busy = found.available.any((one) => one.busy);
  final List<PluginUpdate> waiting, ready, putOff;
  final bool busy;
  bool get empty => waiting.isEmpty && ready.isEmpty && putOff.isEmpty;
  int get count => waiting.length + ready.length;
  bool get several =>
      ready.where((one) => !one.rejected && !one.busy).length > 1;
}

extension PluginUpdateFacts on PluginUpdate {
  bool get busy => progress?.current?.state == MarketplaceStepState.now;
}
