import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import 'admin/advanced.dart';
import 'admin/backups.dart';
import 'admin/common.dart';
import 'admin/details.dart';
import 'admin/feedback.dart';
import 'admin/helpers.dart';
import 'admin/identity.dart';
import 'admin/intelligence.dart';
import 'admin/jobs.dart';
import 'admin/keys.dart';
import 'admin/metadata.dart';
import 'admin/music.dart';
import 'admin/phone_style.dart';
import 'admin/place.dart';
import 'admin/problems.dart';
import 'admin/server_address.dart';
import 'admin/server_card.dart';
import 'admin/server_home.dart';
import 'admin/server_libraries.dart';
import 'admin/server_people.dart';
import 'admin/server_updates.dart';
import 'admin/slots.dart';
import 'admin/special_days.dart';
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
      ReaderNavigation.of(context)?.current(next.location(context.words));
    });
  }

  Future<void> openPhone(OwnerPlace next) async {
    final w = context.words;
    await Navigator.of(context).push<void>(
      SettingsDetail<void>(
        title: next.title(w),
        sheet: inSettingsSheet(context),
        reduced: MediaQuery.disableAnimationsOf(context),
        settings: RouteSettings(arguments: next.location(w)),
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

  Widget content(Json overview) {
    final api = widget.access.api;
    return switch (place) {
      OwnerPlace.overview => AdminDevicesScope(
        api,
        newCode: enterCode,
        builder: (_, devices) => ServerHome(
          api,
          overview,
          open: openPhone,
          setUp: continueSetup,
          offer: AdminLinkOffer(devices),
        ),
      ),
      OwnerPlace.libraries => ServerLibraries(api, open: openPhone),
      OwnerPlace.readers => AdminDevicesScope(
        api,
        newCode: enterCode,
        builder: (_, devices) => ServerPeople(api, devices, open: openPhone),
      ),
      OwnerPlace.identity => OwnerIdentity(api, edits: edits),
      OwnerPlace.intelligence => OwnerIntelligence(api),
      OwnerPlace.plugins => _PhonePlugins(api),
      OwnerPlace.specialDays => SpecialDays(api),
      OwnerPlace.jobs => OwnerJobs(api),
      OwnerPlace.keys => OwnerKeys(
        api,
        takeAgentCode: widget.access.takeAgentCode,
      ),
      OwnerPlace.settings => OwnerDetails(api),
      OwnerPlace.feedback => OwnerFeedback(api),
      OwnerPlace.backups => BackupsPage(api, framed: false),
      OwnerPlace.problems => OwnerProblems(api),
      OwnerPlace.advanced => OwnerAdvanced(api, openPhone),
      OwnerPlace.automations => MetadataJobs(api),
      OwnerPlace.customPlugins => CustomPluginsBody(api),
      OwnerPlace.music => OwnerMusic(api, openPhone),
      OwnerPlace.video => OwnerVideo(api, openPhone),
      OwnerPlace.address => SecureAddress(api),
      OwnerPlace.helpers => OwnerHelpers(api),
      OwnerPlace.updates => ServerUpdates(api, openPhone),
    };
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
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
      child: page(context),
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
      if (overview == null && await _signingIn()) return;
      if (!mounted) return;
      setState(() {
        check = Future.value(overview);
      });
    } on Object catch (_) {}
    await fresh.pull();
  }

  Future<bool> _signingIn() async {
    try {
      return await check == null;
    } on Object catch (_) {
      return false;
    }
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

  Widget page(BuildContext context) {
    final w = context.words;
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
              home || guest ? w.phoneYourServer : place.title(w),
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
                          child: content(overview),
                        ),
                      ),
                    );
                  },
                  retry: recheck,
                  failure: away,
                ),
              ],
              pictured: drawn.contains(place),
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
