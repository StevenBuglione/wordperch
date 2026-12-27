import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reader_automations.dart';
import '../../ui/worded_end.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'activity.dart';
import 'copy.dart';

String _about(ReaderStrings w, Json target) =>
    target['reason'] as String? ??
    switch (target['target']) {
      'markdown' => w.settingsTargetMarkdownNote,
      'webhook' => w.settingsTargetWebhookNote,
      'readwise' => w.settingsTargetReadwiseNote,
      _ => w.settingsTargetPluginNote(target['plugin']),
    };
String _detail(ReaderStrings w, String kind) => switch (kind) {
  'webhook' => w.settingsWebhookHint,
  'markdown' => w.settingsFolderHint,
  'readwise' => w.settingsReadwiseHint,
  _ => '',
};

class Destinations extends StatefulWidget {
  const Destinations(this.store, this.snapshot, this.change, {super.key});
  final ReaderAutomations store;
  final AutomationSummary snapshot;
  List<Json> get targets => snapshot.targets;
  final ChangeAutomation change;
  @override
  State<Destinations> createState() => _DestinationsState();
}

class _DestinationsState extends State<Destinations> {
  final name = TextEditingController(), detail = TextEditingController();
  Json? chosen;
  Set<String> events = {'highlight.created', 'note.created'};
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  @override
  void dispose() {
    name.dispose();
    detail.dispose();
    super.dispose();
  }

  @override
  void didUpdateWidget(Destinations oldWidget) {
    super.didUpdateWidget(oldWidget);
    final prior = chosen;
    if (prior == null || widget.targets.contains(prior)) return;
    final fresh = widget.targets
        .where(
          (row) =>
              row['target'] == prior['target'] &&
              row['plugin'] == prior['plugin'] &&
              row['hook'] == prior['hook'] &&
              row['available'] != false,
        )
        .firstOrNull;
    if (fresh == null) {
      select(null);
    } else {
      chosen = fresh;
      events.removeWhere((e) => !(fresh['events'] as List).contains(e));
    }
  }

  void select(Json? target) {
    detail.clear();
    chosen = target;
    errorSaid = null;
    if (target != null) {
      final available = (target['events'] as List).cast<String>();
      events = events.where(available.contains).toSet();
      if (events.isEmpty && available.isNotEmpty) events.add(available.first);
    }
  }

  Future<void> save(Json target) async {
    final label = name.text.trim().isEmpty
        ? target['label'] as String
        : name.text.trim();
    final value = detail.text.trim(), store = widget.store;
    setState(() => errorSaid = null);
    await widget.change(() async {
      String? secret;
      try {
        secret = await store.create(target, label, events, value);
      } on ApiFailure catch (e) {
        if (!mounted) rethrow;
        setState(
          () => errorSaid = (w) => switch (e.code) {
            'automation_limit' => w.settingsAutomationLimit,
            'invalid_automation' => switch (target['target']) {
              'webhook' => w.settingsAutomationBadUrl,
              'markdown' => w.settingsAutomationBadFolder,
              _ => w.settingsAutomationBadOther,
            },
            _ => humanError(e),
          },
        );
        return widget.snapshot;
      }
      if (mounted) {
        name.clear();
        setState(() => select(null));
        if (secret != null) {
          await revealOnce(
            context,
            context.words.settingsSigningSecretFor(label),
            context.words.settingsSecret,
            secret,
            help: context.words.connectOnceSigning,
          );
        }
      }
      return store.load();
    });
  }

  Widget _state(Json target) => Text(
    target['available'] == false
        ? context.words.commonOff
        : target == chosen
        ? context.words.commonCancel
        : context.words.settingsSetUp,
  );

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      AccountGroup(context.words.settingsAddAutomationTitle, [
        for (final target in widget.targets)
          ListTile(
            title: Text(target['label'] as String),
            subtitle: stacksRows(context)
                ? Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(_about(context.words, target)),
                      EndBelow(_state(target)),
                    ],
                  )
                : Text(_about(context.words, target)),
            trailing: stacksRows(context) ? null : _state(target),
            onTap: target['available'] == false
                ? null
                : () =>
                      setState(() => select(chosen == target ? null : target)),
          ),
      ]),
      if (chosen case final target?) ...[
        AccountGroup(context.words.settingsWhatToSend, [
          for (final kind in (target['events'] as List).cast<String>())
            SwitchListTile.adaptive(
              title: Text(eventLabel(context.words, kind)),
              value: events.contains(kind),
              onChanged: (enabled) => setState(() {
                if (enabled) {
                  events.add(kind);
                } else if (events.length > 1) {
                  events.remove(kind);
                }
              }),
            ),
        ]),
        AccountGroup(context.words.settingsDetails, [
          Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: displayOf(context).mobile ? 12 : 0,
              children: [
                TextField(
                  controller: name,
                  maxLength: 60,
                  decoration: InputDecoration(
                    labelText: context.words.settingsName,
                    hintText: context.words.clientBookClub,
                    counterText: '',
                  ),
                ),
                if (_detail(
                  context.words,
                  target['target'] as String,
                ).isNotEmpty)
                  TextField(
                    key: ValueKey(target['target']),
                    controller: detail,
                    keyboardType: target['target'] == 'webhook'
                        ? TextInputType.url
                        : TextInputType.text,
                    enableSuggestions: false,
                    autocorrect: false,
                    obscureText: target['target'] == 'readwise',
                    autofillHints: null,
                    decoration: InputDecoration(
                      labelText: _detail(
                        context.words,
                        target['target'] as String,
                      ),
                    ),
                  ),
                if (error != null)
                  Semantics(
                    liveRegion: true,
                    child: Text(
                      error!,
                      style: TextStyle(
                        color: Theme.of(context).colorScheme.error,
                      ),
                    ),
                  ),
                const SizedBox(height: 16),
                Align(
                  alignment: Alignment.centerRight,
                  child: OutlinedButton(
                    onPressed: events.isEmpty ? null : () => save(target),
                    child: Text(context.words.settingsAddAutomation),
                  ),
                ),
              ],
            ),
          ),
        ]),
      ],
    ],
  );
}
