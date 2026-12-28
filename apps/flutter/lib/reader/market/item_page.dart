import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart' show PluginFolders;
import '../../data/marketplace.dart';
import '../../ui/leave_page.dart';
import '../../ui/whole_words.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../admin/agent_downloads.dart';
import '../admin/common.dart';
import '../admin/decision_sheet.dart';
import '../admin/plugin_folders.dart';
import '../admin/plugins.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'custom_plugins_page.dart';
import 'live.dart';
import 'parts.dart';
import 'progress.dart';
import 'release_review.dart';
import 'sign_in_after.dart';
import 'voice_service_page.dart';

class PluginItemPage extends StatefulWidget {
  const PluginItemPage(
    this.shop,
    this.item, {
    this.connecting = false,
    super.key,
  });
  final PluginShop shop;
  final MarketplaceItem item;
  final bool connecting;

  @override
  State<PluginItemPage> createState() => _PluginItemPageState();
}

class _PluginItemPageState extends State<PluginItemPage> {
  PluginShop get shop => widget.shop;
  AiSignIn? _signIn;
  bool _asked = false;

  Future<MarketplaceItem> _load() async {
    final found = await shop.browse();
    final registry = widget.item.registry;
    return found.items.firstWhere(
      (item) => item.id == widget.item.id && item.registry == registry,
      orElse: () => widget.item,
    );
  }

  void _seen(MarketplaceItem? before, MarketplaceItem now) {
    final provider = now.program?.provider;
    if (provider == null ||
        !now.isInstalled ||
        now.program?.installed == null) {
      return;
    }
    final finished = before != null && before.isInstalling && !now.isInstalling;
    if (_asked && !finished) return;
    _asked = true;
    unawaited(_find(provider, start: finished && widget.connecting));
  }

  Future<void> _find(String provider, {required bool start}) async {
    AiSignIn? found;
    try {
      found = await AiSignIn.find(shop.api, provider);
    } on Object catch (_) {}
    if (!mounted) return;
    setState(() => _signIn = found);
    if (start && found != null && !found.account.linked) await _connect(found);
  }

  Future<void> _connect(AiSignIn signIn) async {
    if (ModalRoute.isCurrentOf(context) == false) return;
    final connected = await signIn.start(context);
    if (!mounted) return;
    if (connected && widget.connecting) {
      leavePage(context, true);
      return;
    }
    await _find(signIn.account.id, start: false);
  }

  Future<void> _remove(
    MarketplaceItem item,
    LiveState<MarketplaceItem> live,
  ) async {
    final keeps = item.isAi || item.keeps == true;
    final choice = await showRemoval(
      context,
      (w) => w.marketRemoveTitle(item.name_),
      (w) => [
        ?item.stops,
        if (!item.isAi) w.marketRemoveTakes,
        if (keeps) item.isAi ? w.marketRemoveAi : w.marketRemovePlain,
      ],
      keep: (w) => !keeps
          ? w.commonRemove
          : item.isAi
          ? w.marketRemoveKeep
          : w.marketRemoveKeepData,
      everything: !keeps
          ? null
          : (w) => item.isAi ? w.marketRemoveDelete : w.marketRemoveDeleteData,
    );
    if (choice == null || !mounted) return;
    final removed = await live.change(() async {
      await shop.remove(item, keepSignIns: choice != RemovalChoice.everything);
      return null;
    });
    if (!removed || !mounted) return;
    toastUnseen(context, context.words.marketRemoved(item.name_));
    if (!shop.powers.browse) {
      leavePage(context);
      return;
    }
    setState(() => _signIn = null);
  }

  Future<void> _addItsFile(LiveState<MarketplaceItem> live) async {
    await openPreference<void>(context, CustomPluginsPage(shop.api));
    await live.reload();
  }

  Future<void> _switch(
    MarketplaceItem item,
    LiveState<MarketplaceItem> live,
  ) async {
    final off = item.state == MarketplaceState.off;
    final stops = item.stops;
    if (!off && stops != null) {
      final agreed = await showDecision(
        context,
        (w) => w.marketTurnOffTitle(item.name_),
        (w) => [stops, w.marketTurnOffKeeps],
        (w) => w.marketTurnOff,
      );
      if (!agreed || !mounted) return;
    }
    await live.change(() async {
      await shop.api.call(
        off ? Operation.adminPluginEnable : Operation.adminPluginDisable,
        path: {'id': item.id},
      );
      return null;
    });
  }

  @override
  Widget build(BuildContext context) => MarketPage('', [
    Live<MarketplaceItem>(
      load: _load,
      busy: (item) => item.isInstalling,
      seen: _seen,
      builder: (context, item, live) {
        final actions = _actions(context, item, live);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _Heading(item),
            ...actions,
            if (actions.lastOrNull is! ReleaseOrigin)
              const SizedBox(height: 26),
            ..._facts(context, item),
            if (item.isInstalled) ...[
              if (item.permissions.contains('folders:read'))
                _Folders(shop.api, item.id),
              _Settings(shop.api, item.id, key: ValueKey(item.version)),
              if (!item.isUpdating) _manage(context, item, live),
            ] else if (item.isMissing)
              PhoneGroup([_removal(context, item, live)]),
          ],
        );
      },
    ),
  ]);

  List<Widget> _actions(
    BuildContext context,
    MarketplaceItem item,
    LiveState<MarketplaceItem> live,
  ) {
    final w = context.words;
    final progress = item.progress;
    final action = item.allowed(shop.powers);
    final change = live.changing
        ? null
        : () async {
            final release = item.release;
            if (release != null) {
              final program = item.program;
              final agreed = await reviewRelease(
                context,
                release,
                title: item.name_,
                version: item.version,
                maker: item.maker,
                permissions: item.permissions,
                additions: item.asks,
                program: program == null
                    ? null
                    : '${program.name_} ${program.version} · ${program.vendor}',
                confirm: (w) => action == MarketplaceAction.update
                    ? w.marketUpdate
                    : action == MarketplaceAction.approve
                    ? w.marketAllow
                    : w.marketInstall,
              );
              if (!agreed || !live.mounted) return;
            }
            await live.change(() => shop.get(item));
          };
    return [
      if (item.problem case final problem?
          when progress == null && action != MarketplaceAction.follow)
        Padding(
          padding: const EdgeInsets.only(bottom: 14),
          child: _Problem(problem, item.state),
        ),
      if (progress != null) ...[
        InstallProgress(item, progress),
        const SizedBox(height: 14),
      ],
      if (item.state == MarketplaceState.needsApproval && item.problem == null)
        Padding(
          padding: const EdgeInsets.only(bottom: 14),
          child: _Problem(w.marketNeedsNote, item.state),
        ),
      if (item.release case final release? when shop.powers.install)
        ReleaseOrigin(release),
      if (item.asks.isNotEmpty && action.installs)
        MarketPoints(
          action == MarketplaceAction.approve ? w.marketAsks : w.marketAsksNew,
          item.asks,
        ),
      if (action == MarketplaceAction.follow) ...[
        if (progress != null && item.isAi && !item.isUpdating)
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 20, 14),
            child: text(w.marketLeave, PhoneType.note, color: muted),
          ),
        MarketButton(
          w.commonCancel,
          live.changing ? null : () => live.change(() => shop.cancel(item)),
          quiet: true,
        ),
      ] else if (action.installs) ...[
        MarketButton(switch (action) {
          MarketplaceAction.retry => w.marketRetry,
          MarketplaceAction.update => w.marketUpdate,
          MarketplaceAction.approve => w.marketAllow,
          _ => w.marketInstall,
        }, change),
        const SizedBox(height: 12),
        _Terms(item),
      ],
      if (item.needsItsFile && shop.powers.install)
        MarketButton(
          w.marketCustom,
          () => unawaited(_addItsFile(live)),
          quiet: true,
        ),
      if (item.state == MarketplaceState.off) ...[
        MarketButton(
          w.marketTurnOn,
          live.changing ? null : () => unawaited(_switch(item, live)),
        ),
        const SizedBox(height: 12),
        _Line(w.marketOffNote),
      ] else if (item.isVoiceService && item.isInstalled)
        MarketButton(
          w.adminVoiceConnect,
          () => unawaited(
            openPreference<void>(context, VoiceServicePage(shop.api)),
          ),
        ),
      if (item.isAi && item.isInstalled) ..._signedIn(context, item),
    ];
  }

  List<Widget> _signedIn(BuildContext context, MarketplaceItem item) {
    final w = context.words;
    final signIn = _signIn;
    if (item.state != MarketplaceState.installed &&
        item.state != MarketplaceState.update) {
      return const [];
    }
    if (signIn == null) return [_Line(w.marketSignInLater)];
    if (signIn.account.linked) {
      return [_Line(w.marketConnected, icon: Icons.check_circle)];
    }
    return [
      MarketButton(w.marketSignIn, () => unawaited(_connect(signIn))),
      const SizedBox(height: 12),
      _Line(w.marketReady(item.name_)),
    ];
  }

  List<Widget> _facts(BuildContext context, MarketplaceItem item) {
    final w = context.words;
    final data = item.data;
    return [
      if (!item.reviewed)
        PhoneGroup([
          PhoneRow(
            item.registry == null
                ? w.marketNotReviewedFile
                : w.marketNotReviewed(item.release?.source ?? item.maker),
          ),
        ]),
      MarketPoints(w.marketYouGet, item.gets, icon: Icons.check),
      MarketPoints(w.marketKnow, item.know, icon: Icons.info_outline),
      MarketPoints(w.marketSees, [
        ...item.sees,
        if (item.category == MarketplaceCategory.bookDetails)
          w.addingPrivateIncluded,
      ], icon: Icons.visibility_outlined),
      if (data != null)
        PhoneGroup([
          PhoneRow(w.marketDataTo, subtitle: data.to),
          PhoneRow(w.marketDataKept, subtitle: data.kept),
          PhoneRow(
            w.marketDataPays,
            subtitle: switch (data.paidBy) {
              PluginPayer.nobody => w.marketPaysNobody,
              PluginPayer.owner => w.marketPaysOwner,
              PluginPayer.reader => w.marketPaysReader,
            },
          ),
        ], title: w.marketData),
    ];
  }

  Widget _manage(
    BuildContext context,
    MarketplaceItem item,
    LiveState<MarketplaceItem> live,
  ) {
    final w = context.words;
    final off = item.state == MarketplaceState.off;
    final version = item.installed, program = item.program;
    return PhoneGroup([
      if (version != null)
        PhoneRow(
          w.marketVersion,
          value: version,
          subtitle: switch (program?.installed) {
            final runs? => w.marketRunsOn(program!.vendor, runs),
            null => null,
          },
        ),
      if (item.state != MarketplaceState.blocked &&
          item.state != MarketplaceState.needsApproval)
        PhoneRow(
          off ? w.marketTurnOn : w.marketTurnOff,
          tint: Tones.of(context).accent,
          disclosure: false,
          onTap: live.changing ? null : () => unawaited(_switch(item, live)),
        ),
      _removal(context, item, live),
    ]);
  }

  Widget _removal(
    BuildContext context,
    MarketplaceItem item,
    LiveState<MarketplaceItem> live,
  ) => PhoneRow(
    context.words.commonRemove,
    tint: stateColor(context, MarketplaceState.failed),
    disclosure: false,
    onTap: live.changing ? null : () => unawaited(_remove(item, live)),
  );
}

class _Heading extends StatelessWidget {
  const _Heading(this.item);
  final MarketplaceItem item;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final below = largeText(context);
    final icon = MarketIcon(item.icon, side: 84);
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: !stacksRows(context)
              ? text(
                  item.name_,
                  27,
                  weight: FontWeight.w700,
                  tracking: -.6,
                  height: 1.12,
                  phone: PhoneText.title,
                )
              : LayoutBuilder(
                  builder: (context, room) => WholeWords(
                    item.name_,
                    PhoneText.title.size,
                    room: room.maxWidth,
                    weight: FontWeight.w700,
                    tracking: -.6,
                    height: 1.12,
                  ),
                ),
        ),
        if (item.maker.isNotEmpty) ...[
          const SizedBox(height: 5),
          text(makers(w, item), PhoneType.detail, color: muted, height: 1.25),
        ],
      ],
    );
    return Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(4, 0, 4, 22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (below) ...[
            Align(alignment: AlignmentDirectional.centerStart, child: icon),
            const SizedBox(height: 14),
            words,
          ] else
            Row(
              children: [
                icon,
                const SizedBox(width: 16),
                Expanded(child: words),
              ],
            ),
          const SizedBox(height: 14),
          text(item.summary, PhoneType.row, height: 1.3, tracking: -.12),
        ],
      ),
    );
  }
}

class _Problem extends StatelessWidget {
  const _Problem(this.message, this.state);
  final String message;
  final MarketplaceState state;

  @override
  Widget build(BuildContext context) => PhoneGroup([
    PhoneRow(
      message,
      leading: WpGlyph(
        Icons.error_outline,
        size: 22,
        color: stateColor(context, state),
      ),
    ),
  ]);
}

class _Line extends StatelessWidget {
  const _Line(this.message, {this.icon});
  final String message;
  final IconData? icon;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 20),
    child: Text.rich(
      TextSpan(
        children: [
          if (icon != null)
            WidgetSpan(
              alignment: PlaceholderAlignment.middle,
              child: Padding(
                padding: const EdgeInsetsDirectional.only(end: 6),
                child: WpGlyph(icon, size: 18, color: phoneTint),
              ),
            ),
          TextSpan(text: message),
        ],
        style: type(
          PhoneType.note,
          color: Tones.of(context).secondary,
          height: 1.3,
        ),
      ),
      textAlign: TextAlign.center,
    ),
  );
}

class _Terms extends StatelessWidget {
  const _Terms(this.item);
  final MarketplaceItem item;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final program = item.program;
    final known = item.size > 0;
    final size = w.figures(megabytes(item.size));
    return Column(
      children: [
        if (program != null || known)
          _Line(
            program == null
                ? w.marketPluginSize(size)
                : [
                    w.marketTerms(program.vendor),
                    if (known) w.marketSize(size, program.vendor),
                  ].join(' '),
          ),
        if (program != null)
          TextButton(
            style: TextButton.styleFrom(
              foregroundColor: Tones.of(context).accent,
              minimumSize: const Size(44, 44),
              textStyle: type(PhoneType.heading, weight: FontWeight.w500),
            ),
            onPressed: () => unawaited(openTerms(context, program.terms)),
            child: Text(w.marketReadTerms),
          ),
      ],
    );
  }
}

class _Folders extends StatelessWidget {
  const _Folders(this.api, this.id);
  final Api api;
  final String id;

  @override
  Widget build(BuildContext context) => OwnerSection(
    api,
    Operation.getAdminPluginFolders,
    path: {'id': id},
    poll: const Duration(seconds: 2),
    pollWhile: (data) =>
        PluginFolderGroup.reading(PluginFolders.fromJson(data)),
    (context, data, page) =>
        PluginFolderGroup(id, PluginFolders.fromJson(data), page),
  );
}

class _Settings extends StatelessWidget {
  const _Settings(this.api, this.id, {super.key});
  final Api api;
  final String id;

  @override
  Widget build(BuildContext context) =>
      OwnerSection(api, Operation.getAdminPlugins, (context, data, page) {
        final plugin = items(
          data,
          'plugins',
        ).where((plugin) => plugin['id'] == id).firstOrNull;
        final settings = plugin == null
            ? const <Json>[]
            : items(plugin, 'settings');
        if (settings.isEmpty) return const SizedBox.shrink();
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            section(context.words.settingsTitle),
            panel([PluginSettings(settings, id, page)]),
          ],
        );
      });
}
