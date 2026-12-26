import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/setup.dart';
import '../ui/glass_menu.dart';
import '../ui/menu_button.dart';
import '../ui/wp_glyph.dart';
import 'admin/advanced.dart';
import 'admin/backups.dart';
import 'admin/common.dart';
import 'admin/details.dart';
import 'admin/feedback.dart';
import 'admin/helpers.dart';
import 'admin/home.dart';
import 'admin/identity.dart';
import 'admin/intelligence.dart';
import 'admin/jobs.dart';
import 'admin/keys.dart';
import 'admin/libraries.dart';
import 'admin/metadata.dart';
import 'admin/music.dart';
import 'admin/overview.dart';
import 'admin/phone_overview.dart';
import 'admin/phone_style.dart';
import 'admin/place.dart';
import 'admin/plugins.dart';
import 'admin/problems.dart';
import 'admin/readers.dart';
import 'admin/server_address.dart';
import 'admin/server_card.dart';
import 'admin/server_home.dart';
import 'admin/server_libraries.dart';
import 'admin/server_people.dart';
import 'admin/server_updates.dart';
import 'admin/settings.dart';
import 'admin/slots.dart';
import 'admin/trusted_devices.dart';
import 'admin/video.dart';
import 'i18n/language.dart';
import 'market/custom_plugins_page.dart';
import 'market/plugins_page.dart';
import 'session_host.dart';
import 'settings/fresh.dart';
import 'settings/heading.dart';
import 'settings/pane.dart';
import 'settings/phone_rows.dart';
import 'settings/route.dart';

class OwnerPage extends StatefulWidget implements BroadSettings {
  const OwnerPage(
    this.access, {
    super.key,
    this.reader = false,
    this.runsServer = false,
    this.initial,
  });
  final Access access;
  final bool reader, runsServer;
  final String? initial;

  @override
  bool get broad => broadPlace(initial);
  @override
  State<OwnerPage> createState() => _OwnerPage();
}

class _OwnerPage extends State<OwnerPage> {
  late Future<Json?> check = widget.access.owner();
  late OwnerPlace place = OwnerPlace.fromPath(widget.initial);
  Future<void> continueSetup() async {
    await showPage<void>(
      context,
      setupWizardPage(context, widget.access, reading: widget.reader),
      location: ReaderLocation.setup,
    );
    if (mounted) move(OwnerPlace.overview);
  }

  int revision = 0;
  final edits = GroupEdits();
  final fresh = Freshness();
  void move(OwnerPlace next) async {
    if (place == OwnerPlace.identity && !await edits.canLeave()) return;
    if (!mounted) return;
    setState(() {
      place = next;
      revision++;
      ReaderNavigation.of(context)?.current(
        next.location(context.words, phone: displayOf(context).mobile),
      );
    });
  }

  Future<void> openPhone(OwnerPlace next) async {
    final w = context.words;
    final phone = displayOf(context).mobile;
    await Navigator.of(context).push<void>(
      SettingsDetail<void>(
        title: next.title(w, phone: phone),
        sheet: inSettingsSheet(context),
        reduced: MediaQuery.disableAnimationsOf(context),
        settings: RouteSettings(arguments: next.location(w, phone: phone)),
        builder: (_) =>
            OwnerPage(widget.access, reader: widget.reader, initial: next.path),
      ),
    );
    if (mounted) await refresh();
  }

  Future<void> enterCode() async {
    final title = context.words.phoneYourServer;
    await Navigator.of(context).push<void>(
      SettingsDetail<void>(
        title: title,
        sheet: inSettingsSheet(context),
        reduced: MediaQuery.disableAnimationsOf(context),
        settings: const RouteSettings(arguments: ReaderLocation.admin),
        builder: (page) => PhoneOwnerStyle(
          child: PhoneSettingsPage(title, [
            adminSignInPage(
              widget.access,
              byCode: true,
              entered: () => Navigator.pop(page),
            ),
          ]),
        ),
      ),
    );
    if (mounted) recheck();
  }

  Widget tab(OwnerPlace p) => ListTile(
    leading: WpGlyph(p.icon),
    selected: place == p,
    selectedColor: GlassSurface.selection(context),
    selectedTileColor: Tones.of(context).ink.withValues(alpha: .10),
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(17)),
    title: text(
      p.title(context.words),
      16,
      lines: 2,
      bold: place == p,
      color: place == p
          ? GlassSurface.selection(context)
          : Tones.of(context).ink,
      phone: PhoneText.body,
    ),
    onTap: () => move(p),
  );
  Widget content({Json? phoneOverview}) {
    final api = widget.access.api;
    final phone = displayOf(context).mobile;
    return switch (place) {
      OwnerPlace.overview when phone && phoneOverview != null =>
        AdminDevicesScope(
          api,
          newCode: enterCode,
          builder: (_, devices) => ServerHome(
            api,
            phoneOverview,
            open: openPhone,
            setUp: continueSetup,
            offer: AdminLinkOffer(devices),
          ),
        ),
      OwnerPlace.overview => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          OwnerSection(api, Operation.setupProgress, (c, data, p) {
            final left = items(data, 'steps')
                .where((step) => step['state'] != 'done')
                .map((step) => setupSteps[step['id']])
                .nonNulls;
            if (data['dismissed'] == true ||
                data['finished'] == true ||
                left.isEmpty) {
              return const SizedBox.shrink();
            }
            return panel([
              text(context.words.setupFinishCardTitle, 17, bold: true),
              Text(left.join(', ')),
              actions([
                TextButton(
                  onPressed: continueSetup,
                  child: Text(context.words.setupContinueSetup),
                ),
                TextButton(
                  onPressed: () => p.send(
                    Operation.changeSetup,
                    body: {'action': 'dismiss'},
                  ),
                  child: Text(context.words.clientIMDone),
                ),
              ]),
            ]);
          }),
          if (phoneOverview != null)
            AdminDevicesScope(
              api,
              builder: (_, devices) => AdminDevicesAround(
                devices,
                PhoneOwnerOverview(phoneOverview, openPhone),
              ),
            )
          else
            OwnerOverview(api, () => move(OwnerPlace.libraries)),
        ],
      ),
      OwnerPlace.libraries when phone => ServerLibraries(api, open: openPhone),
      OwnerPlace.libraries => OwnerLibraries(api),
      OwnerPlace.readers when phone => AdminDevicesScope(
        api,
        newCode: enterCode,
        builder: (_, devices) => ServerPeople(api, devices, open: openPhone),
      ),
      OwnerPlace.readers => OwnerReaders(api),
      OwnerPlace.identity => OwnerIdentity(api, edits: edits),
      OwnerPlace.home => OwnerHome(api),
      OwnerPlace.intelligence => OwnerIntelligence(api),
      OwnerPlace.plugins when phone => _PhonePlugins(api),
      OwnerPlace.plugins =>
        displayOf(context).readerChrome
            ? PluginsBody(api)
            : Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [PluginsBody(api, custom: false), OwnerPlugins(api)],
              ),
      OwnerPlace.jobs => OwnerJobs(api),
      OwnerPlace.keys => OwnerKeys(
        api,
        takeAgentCode: widget.access.takeAgentCode,
      ),
      OwnerPlace.settings when phone => OwnerDetails(api),
      OwnerPlace.settings => OwnerSettings(api),
      OwnerPlace.feedback => OwnerFeedback(api),
      OwnerPlace.backups => BackupsPage(api, framed: false),
      OwnerPlace.problems => OwnerProblems(api),
      OwnerPlace.advanced => OwnerAdvanced(api, openPhone),
      OwnerPlace.automations => MetadataJobs(api),
      OwnerPlace.customPlugins => CustomPluginsBody(api),
      OwnerPlace.music => OwnerMusic(api, phone ? openPhone : move),
      OwnerPlace.video => OwnerVideo(api, phone ? openPhone : move),
      OwnerPlace.address => SecureAddress(api),
      OwnerPlace.helpers => OwnerHelpers(api),
      OwnerPlace.updates => ServerUpdates(api, phone ? openPhone : move),
    };
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (displayOf(context).mobile) place = place.onPhone;
    if (place == OwnerPlace.customPlugins &&
        !widget.access.api.powers.develop) {
      place = OwnerPlace.plugins;
    }
  }

  @override
  Widget build(BuildContext context) {
    return NotificationListener<OwnerExpired>(
      onNotification: (_) {
        recheck();
        return true;
      },
      child: displayOf(context).readerChrome
          ? phonePage(context)
          : widePage(context),
    );
  }

  void recheck() {
    setState(() {
      check = widget.access.owner();
    });
  }

  Future<void> refresh() async {
    try {
      final overview = await widget.access.owner();
      if (!mounted) return;
      setState(() => check = Future.value(overview));
    } on Object catch (_) {}
    await fresh.pull();
  }

  Widget signIn() => widget.access.holdsOwner
      ? adminSignInPage(
          widget.access,
          entered: recheck,
          runsServer: widget.runsServer,
        )
      : Notice(context.words.clientSignInAsTheOwnerToManage);

  Widget corner(String label, IconData icon, VoidCallback run) =>
      GlassSurface(child: circle(label, icon, run, flat: true));

  static const drawn = {
    OwnerPlace.overview,
    OwnerPlace.readers,
    OwnerPlace.libraries,
    OwnerPlace.backups,
    OwnerPlace.plugins,
    OwnerPlace.updates,
  };

  Widget away(Object failure) => ServerAway(failure, recheck);

  Widget paned(BuildContext context, Widget form) => SettingsPane.holds(context)
      ? Align(
          alignment: AlignmentDirectional.topStart,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 480),
            child: form,
          ),
        )
      : form;

  Widget phonePage(BuildContext context) {
    final w = context.words;
    final phone = displayOf(context).mobile;
    final home = place == OwnerPlace.overview;
    return PhoneOwnerStyle(
      child: FreshScope(
        freshness: fresh,
        refresh: refresh,
        child: FutureBuilder(
          future: check,
          builder: (context, status) {
            final guest =
                status.connectionState == ConnectionState.done &&
                !status.hasError &&
                status.data == null;
            return PhoneSettingsPage(
              home || guest
                  ? phone
                        ? w.phoneYourServer
                        : w.clientAdministration
                  : phone
                  ? place.title(w, phone: true)
                  : place == OwnerPlace.settings
                  ? w.adminServerSettings
                  : place.title(w),
              [
                Pending(
                  check,
                  (overview) {
                    if (overview == null) return paned(context, signIn());
                    return Align(
                      alignment: Alignment.topCenter,
                      child: ConstrainedBox(
                        constraints: BoxConstraints(
                          maxWidth: SettingsPane.holds(context)
                              ? double.infinity
                              : 760,
                        ),
                        child: SizedBox(
                          key: ValueKey((place, revision)),
                          width: double.infinity,
                          child: content(phoneOverview: overview),
                        ),
                      ),
                    );
                  },
                  retry: recheck,
                  failure: phone ? away : null,
                ),
              ],
              rides: phone && drawn.contains(place),
              leading: Navigator.canPop(context)
                  ? null
                  : home || guest
                  ? const SizedBox(width: 44)
                  : corner(
                      w.commonBack,
                      Icons.arrow_back_ios_new,
                      () => move(OwnerPlace.overview),
                    ),
              actions: [
                if ((home || guest) && !Navigator.canPop(context))
                  corner(
                    w.clientCloseAdministration,
                    Icons.close_rounded,
                    () => SessionHost.finish(context),
                  ),
              ],
            );
          },
        ),
      ),
    );
  }

  Widget widePage(BuildContext context) {
    return Subpage(
      context.words.clientAdministration,
      Pending(check, (overview) {
        if (overview == null) {
          return widget.access.holdsOwner
              ? SingleChildScrollView(
                  padding: EdgeInsets.fromLTRB(
                    onPhone(context, UiEdge.page, 18),
                    34,
                    onPhone(context, UiEdge.page, 18),
                    48,
                  ),
                  child: signIn(),
                )
              : signIn();
        }
        return LayoutBuilder(
          builder: (c, b) {
            final scale = MediaQuery.textScalerOf(c).scale(1);
            final narrow = b.maxWidth < 850 || b.maxWidth / scale < 720;
            return Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (!narrow)
                  SizedBox(
                    width: (b.maxWidth * .252).clamp(248, 314),
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(16, 14, 0, 22),
                      child: Material(
                        color: Tones.of(c).ink.withValues(alpha: .044),
                        borderRadius: BorderRadius.circular(26),
                        clipBehavior: Clip.antiAlias,
                        child: ListView(
                          padding: const EdgeInsets.fromLTRB(9, 12, 9, 20),
                          children: [for (final p in OwnerPlace.wide) tab(p)],
                        ),
                      ),
                    ),
                  ),
                Expanded(
                  child: Align(
                    alignment: Alignment.topCenter,
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 1100),
                      child: ListView(
                        key: ValueKey((place, revision)),
                        padding: EdgeInsets.fromLTRB(
                          narrow ? onPhone(context, UiEdge.page, 18) : 44,
                          22,
                          narrow ? onPhone(context, UiEdge.page, 18) : 44,
                          64,
                        ),
                        children: [
                          Row(
                            children: [
                              Expanded(
                                child: narrow
                                    ? Align(
                                        alignment: Alignment.centerLeft,
                                        child: GlassMenuButton<OwnerPlace>(
                                          label: context.words.clientAdminPages,
                                          origin: AlignmentDirectional.topStart,
                                          width: 550,
                                          choose: move,
                                          items: [
                                            for (final p in OwnerPlace.wide)
                                              GlassMenuItem(
                                                p,
                                                p.title(context.words),
                                                null,
                                                checked: p == place,
                                              ),
                                          ],
                                          child: Row(
                                            mainAxisSize: MainAxisSize.min,
                                            children: [
                                              Flexible(
                                                child: text(
                                                  place.title(context.words),
                                                  22,
                                                  bold: true,
                                                  phone: PhoneText.lead,
                                                ),
                                              ),
                                              const WpGlyph(Icons.expand_more),
                                            ],
                                          ),
                                        ),
                                      )
                                    : Semantics(
                                        header: true,
                                        child: text(
                                          place.title(context.words),
                                          34,
                                          bold: true,
                                          phone: PhoneText.page,
                                        ),
                                      ),
                              ),
                              IconButton(
                                tooltip: context.words.adminRefresh,
                                onPressed: () => move(place),
                                icon: const WpGlyph(Icons.refresh),
                              ),
                            ],
                          ),
                          gap(22),
                          content(),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            );
          },
        );
      }, retry: () => setState(() => check = widget.access.owner())),
      actions: [
        if (!Navigator.canPop(context))
          IconButton(
            tooltip: context.words.clientCloseAdministration,
            onPressed: () => SessionHost.finish(context),
            icon: const WpGlyph(Icons.close),
          ),
      ],
    );
  }
}

class _PhonePlugins extends StatelessWidget {
  const _PhonePlugins(this.api);
  final Api api;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      PluginsBody(api, custom: false),
      if (api.powers.develop)
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 24),
          child: text(
            context.words.serverPluginsNote,
            PhoneType.note,
            color: muted,
          ),
        ),
    ],
  );
}
