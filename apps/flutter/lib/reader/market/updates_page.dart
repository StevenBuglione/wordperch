import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart';
import '../admin/agent_downloads.dart';
import '../admin/common.dart';
import '../admin/decision.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'live.dart';
import 'parts.dart';
import 'progress.dart';
import 'release_review.dart';

typedef _Live = LiveState<PluginUpdates>;

class PluginUpdatesPage extends StatelessWidget {
  const PluginUpdatesPage(this.shop, {super.key});
  final PluginShop shop;

  Future<void> _all(BuildContext context, _Live live) async {
    var failed = const <PluginUpdateFailure>[];
    await live.change(() async {
      failed = await shop.updateAll();
      return null;
    });
    if (failed.isNotEmpty && context.mounted) {
      toast(
        context,
        [for (final one in failed) '${one.name_}: ${one.problem}'].join('\n'),
      );
    }
  }

  Future<void> _back(
    BuildContext context,
    _Live live,
    PluginChange change,
  ) async {
    final w = context.words;
    final sure = await ownerDecision(
      context,
      w.marketGoBackTitle(change.name_, change.from ?? ''),
      w.marketGoBackHelp(change.to),
      w.marketGoBack,
      destructive: false,
    );
    if (sure ?? false) await live.change(() => shop.goBack(change));
  }

  @override
  Widget build(BuildContext context) =>
      MarketPage(context.words.marketUpdates, [
        Live<PluginUpdates>(
          load: shop.updates,
          busy: (found) => UpdateShelves(found).busy,
          builder: _shelves,
        ),
      ]);

  Widget _shelves(BuildContext context, PluginUpdates found, _Live live) {
    final w = context.words;
    final large = largeText(context);
    final shelves = UpdateShelves(found);
    Future<void> update(PluginUpdate one) async {
      final release = one.release;
      if (release != null) {
        final agreed = await reviewRelease(
          context,
          release,
          title: one.name_,
          version: one.to,
          permissions: one.permissions,
          additions: one.asks,
          confirm: w.marketUpdate,
        );
        if (!agreed || !live.mounted) return;
      }
      await live.change(() => shop.update(one));
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        PhoneGroup([
          PhoneToggle(
            w.marketAuto,
            found.automatic,
            live.changing
                ? null
                : (on) => unawaited(live.change(() => shop.setAutomatic(on))),
          ),
        ], footer: w.marketAutoHelp),
        for (final one in shelves.waiting)
          _Asks(
            one,
            allow: live.changing ? null : () => unawaited(update(one)),
            notNow: live.changing
                ? null
                : () => unawaited(live.change(() => shop.notNow(one))),
          ),
        if (shelves.ready.isNotEmpty)
          PhoneGroup(
            [
              for (final one in shelves.ready)
                _Ready(
                  one,
                  live.changing ? null : () => unawaited(update(one)),
                ),
              if (shelves.several)
                PhoneRow(
                  w.marketUpdateAll,
                  tint: Tones.of(context).accent,
                  disclosure: false,
                  onTap: live.changing
                      ? null
                      : () => unawaited(_all(context, live)),
                ),
            ],
            title: w.marketAvailable,
            indent: large ? 20 : 74,
          )
        else if (shelves.waiting.isEmpty)
          PhoneGroup([
            PhoneRow(found.automatic ? w.marketKept : w.marketUpToDate),
          ]),
        for (final one in shelves.putOff)
          _Asks(
            one,
            allow: live.changing ? null : () => unawaited(update(one)),
          ),
        if (found.recent.isNotEmpty)
          PhoneGroup(
            [
              for (final change in found.recent)
                _Recent(
                  change,
                  live.changing
                      ? null
                      : () => unawaited(_back(context, live, change)),
                ),
            ],
            title: w.marketRecent,
            indent: large ? 20 : 74,
          ),
      ],
    );
  }
}

class _Asks extends StatelessWidget {
  const _Asks(this.update, {required this.allow, this.notNow});
  final PluginUpdate update;
  final VoidCallback? allow, notNow;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final large = largeText(context);
    final progress = update.progress;
    final buttons = [
      if (!update.later) MarketButton(w.marketNotNow, notNow, quiet: true),
      MarketButton(w.marketAllow, allow),
    ];
    return Padding(
      padding: const EdgeInsets.only(bottom: 30),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 4, 18, 8),
            child: Semantics(
              header: true,
              child: text(
                update.later ? w.marketPutOff : w.marketNeedsYou,
                PhoneType.heading,
                weight: FontWeight.w500,
                color: muted,
              ),
            ),
          ),
          Material(
            color: preferenceSurface(context),
            borderRadius: BorderRadius.circular(24),
            child: Padding(
              padding: const EdgeInsets.all(18),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Row(
                    children: [
                      if (!large) ...[
                        MarketIcon(update.icon),
                        const SizedBox(width: 14),
                      ],
                      Expanded(
                        child: text(
                          update.name_,
                          PhoneType.emphasis,
                          weight: FontWeight.w600,
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 12),
                  text(w.marketWants(update.to), PhoneType.row),
                  for (final ask in update.asks)
                    Padding(
                      padding: const EdgeInsets.only(top: 6),
                      child: Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          ExcludeSemantics(
                            child: text('•  ', PhoneType.row, color: muted),
                          ),
                          Expanded(child: text(ask, PhoneType.row)),
                        ],
                      ),
                    ),
                  if (update.terms case final terms?)
                    Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: TextButton(
                        style: TextButton.styleFrom(
                          foregroundColor: Tones.of(context).accent,
                          padding: EdgeInsets.zero,
                          minimumSize: const Size(44, 44),
                        ),
                        onPressed: () => unawaited(openTerms(context, terms)),
                        child: Text(w.marketReadTerms),
                      ),
                    ),
                  const SizedBox(height: 10),
                  text(w.marketKeepsWorking, PhoneType.note, color: muted),
                  const SizedBox(height: 16),
                  if (progress != null)
                    _Working(progress, update.name_)
                  else if (large)
                    ...buttons.expand(
                      (button) => [button, const SizedBox(height: 10)],
                    )
                  else
                    Row(
                      spacing: 12,
                      children: [
                        for (final button in buttons) Expanded(child: button),
                      ],
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Working extends StatelessWidget {
  const _Working(this.progress, this.name);
  final MarketplaceProgress progress;
  final String name;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final problem = progress.problem;
    final stopped = progress.current?.state == MarketplaceStepState.stopped;
    if (stopped) {
      return text(
        problem ?? w.marketStopped,
        PhoneType.detail,
        color: stateColor(context, MarketplaceState.failed),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 8,
      children: [
        text(progressTitle(w, progress), PhoneType.detail, color: muted),
        ProgressLine(progress, name),
      ],
    );
  }
}

class _Entry extends StatelessWidget {
  const _Entry(this.icon, this.name, this.lines, {this.button, this.below});
  final String icon, name;
  final List<String> lines;
  final Widget? button, below;

  @override
  Widget build(BuildContext context) {
    final large = largeText(context);
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(20, 11, 18, 11),
      child: Row(
        children: [
          if (!large) ...[MarketIcon(icon), const SizedBox(width: 14)],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                text(name, PhoneType.row, tracking: -.12),
                for (final line in lines)
                  Padding(
                    padding: const EdgeInsets.only(top: 2),
                    child: text(line, PhoneType.detail, color: muted),
                  ),
                if (below != null)
                  Padding(padding: const EdgeInsets.only(top: 8), child: below),
                if (large && button != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: button,
                    ),
                  ),
              ],
            ),
          ),
          if (!large && button != null) ...[const SizedBox(width: 10), button!],
        ],
      ),
    );
  }
}

class _Ready extends StatelessWidget {
  const _Ready(this.update, this.run);
  final PluginUpdate update;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final progress = update.progress;
    final again = progress?.current?.state == MarketplaceStepState.stopped;
    return _Entry(
      update.icon,
      update.name_,
      [
        w.marketFromTo(update.from, update.to),
        if (update.rejected) w.marketRejected,
      ],
      button: progress == null || again
          ? MarketCapsule(
              again ? w.marketRetry : w.marketUpdate,
              run,
              about: update.name_,
            )
          : null,
      below: progress == null ? null : _Working(progress, update.name_),
    );
  }
}

class _Recent extends StatelessWidget {
  const _Recent(this.change, this.back);
  final PluginChange change;
  final VoidCallback? back;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final from = change.from;
    return _Entry(
      change.icon,
      change.name_,
      [
        change.how == PluginChangeHow.wentBack
            ? w.marketWentBack(change.to)
            : from == null
            ? change.to
            : w.marketFromTo(from, change.to),
        [
          ?dateAt(context, change.at),
          if (change.how == PluginChangeHow.automatic)
            from == null ? w.marketAddedByServer : w.marketUpdatedBySelf,
        ].join(' · '),
      ],
      button: change.canGoBack
          ? MarketCapsule(w.marketGoBack, back, about: change.name_)
          : null,
    );
  }
}
