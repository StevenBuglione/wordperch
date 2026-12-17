import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'session_host.dart';
import 'setup_page.dart';
import '../data/setup.dart';
import 'admin/intelligence.dart';
import 'admin/plugins.dart';
import 'admin/settings.dart';
import 'admin/readers.dart';
import 'admin/identity.dart';
import 'package:flutter/material.dart';
import '../data/access.dart';
import 'admin/common.dart';
import 'admin/home.dart';
import 'admin/jobs.dart';
import 'admin/feedback.dart';
import 'admin/keys.dart';
import 'admin/libraries.dart';
import 'admin/overview.dart';

enum _Place {
  overview('Overview', Icons.grid_view_outlined),
  libraries('Libraries', Icons.library_books_outlined),
  readers('Readers and devices', Icons.people_outline),
  identity('Sign-in', Icons.shield_outlined),
  home('Home', Icons.home_outlined),
  intelligence('AI and X-Ray', Icons.auto_awesome_outlined),
  plugins('Plugins', Icons.extension_outlined),
  jobs('Jobs', Icons.history),
  keys('API keys', Icons.lock_outline),
  feedback('Feedback', Icons.chat_bubble_outline),
  settings('Settings', Icons.settings_outlined);

  const _Place(this.title, this.icon);
  final String title;
  final IconData icon;
}

class OwnerPage extends StatefulWidget {
  const OwnerPage(this.access, {super.key, this.reader = false, this.initial});
  final Access access;
  final bool reader;
  final String? initial;
  @override
  State<OwnerPage> createState() => _OwnerPage();
}

class _OwnerPage extends State<OwnerPage> {
  late var check = widget.access.owner();
  late var place = switch (widget.initial) {
    'sign-in' => _Place.identity,
    'ai' => _Place.intelligence,
    final name =>
      _Place.values.where((p) => p.name == name).firstOrNull ?? _Place.overview,
  };
  Future<void> continueSetup() async {
    await showPage<void>(
      context,
      SetupPage(
        widget.access,
        reading: widget.reader,
        done: (reader) => SessionHost.finish(context, reader),
        openAdmin: () => Navigator.pop(context),
      ),
      location: ReaderLocation.setup,
    );
    if (mounted) move(_Place.overview);
  }

  int revision = 0;
  void move(_Place next) => setState(() {
    place = next;
    revision++;
    final id = switch (next) {
      _Place.identity => 'sign-in',
      _Place.intelligence => 'ai',
      _Place.overview => '',
      _ => next.name,
    };
    ReaderNavigation.of(
      context,
    )?.current(ReaderLocation(['admin', if (id.isNotEmpty) id], next.title));
  });
  Widget tab(_Place p) => ListTile(
    leading: WpGlyph(p.icon),
    selected: place == p,
    selectedTileColor: Tones.of(context).surface(context),
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
    title: Text(p.title),
    onTap: () => move(p),
  );
  Widget content() {
    final api = widget.access.api;
    return switch (place) {
      _Place.overview => Column(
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
                if (MediaQuery.sizeOf(c).width >= 600)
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
          OwnerOverview(api, () => move(_Place.libraries)),
        ],
      ),
      _Place.libraries => OwnerLibraries(api),
      _Place.readers => OwnerReaders(api),
      _Place.identity => OwnerIdentity(api),
      _Place.home => OwnerHome(api),
      _Place.intelligence => OwnerIntelligence(api, widget.reader),
      _Place.plugins => OwnerPlugins(api),
      _Place.jobs => OwnerJobs(api),
      _Place.keys => OwnerKeys(api),
      _Place.settings => OwnerSettings(api),
      _Place.feedback => OwnerFeedback(api),
    };
  }

  @override
  Widget build(BuildContext context) => Subpage(
    context.words.clientAdministration,
    Pending(check, (overview) {
      if (overview == null) {
        return Notice(context.words.clientSignInAsTheOwnerToManage);
      }
      return LayoutBuilder(
        builder: (c, b) {
          final narrow = b.maxWidth < 850;
          return Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (!narrow)
                SizedBox(
                  width: 246,
                  child: ListView(
                    padding: const EdgeInsets.fromLTRB(14, 22, 0, 30),
                    children: [for (final p in _Place.values) tab(p)],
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
                        narrow ? 18 : 44,
                        22,
                        narrow ? 18 : 44,
                        64,
                      ),
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: narrow
                                  ? Align(
                                      alignment: Alignment.centerLeft,
                                      child: Semantics(
                                        container: true,
                                        button: true,
                                        child: PopupMenuButton<_Place>(
                                          tooltip:
                                              context.words.clientAdminPages,
                                          initialValue: place,
                                          onSelected: move,
                                          itemBuilder: (_) => [
                                            for (final p in _Place.values)
                                              PopupMenuItem(
                                                value: p,
                                                child: Text(p.title),
                                              ),
                                          ],
                                          child: Row(
                                            mainAxisSize: MainAxisSize.min,
                                            children: [
                                              Flexible(
                                                child: text(
                                                  place.title,
                                                  22,
                                                  bold: true,
                                                ),
                                              ),
                                              const WpGlyph(Icons.expand_more),
                                            ],
                                          ),
                                        ),
                                      ),
                                    )
                                  : Semantics(
                                      header: true,
                                      child: text(place.title, 34, bold: true),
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
