import 'package:material_ui/material_ui.dart';

import '../../data/free_models.dart';
import '../../data/reading_models.dart';
import '../../data/spending.dart';
import '../../ui/wp_glyph.dart';
import '../chat/terms.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'consent.dart';
import 'sign_in.dart';

class FreeOptions extends StatelessWidget {
  const FreeOptions(
    this.store,
    this.state, {
    required this.connected,
    required this.save,
    required this.reload,
    super.key,
  });
  final ReadingModels store;
  final ModelSettings state;
  final bool connected;
  final Future<bool> Function(Map<String, dynamic>) save;
  final VoidCallback reload;
  @override
  Widget build(BuildContext context) {
    final spending = Spending(store.api, store.reader);
    final free = FreeModels(store.api, store.reader);
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        children: [
          SwitchListTile(
            title: Text(context.words.settingsFreeModelsOnly),
            value: state.freeOnly,
            subtitle: Text(
              state.freeOnly
                  ? context.words.clientNeverAPaidModelWhateverCreditYour
                  : context.words.settingsFreeOnlyOffNote,
            ),
            onChanged: (on) async {
              if (await save({'openRouterFreeOnly': on}) &&
                  context.mounted &&
                  connected) {
                if (!on) {
                  await promptForKey(context, spending, 'openrouter');
                } else if (!state.accepted) {
                  await reviewTerms(context, free);
                }
                reload();
              }
            },
          ),
          if (state.freeOnly) ...[
            ListTile(
              title: Text(context.words.settingsFreeTermsRow),
              subtitle: Text(
                state.accepted
                    ? context.words.clientAcceptedFreeModelsMayKeepWhatYou
                    : context.words.settingsFreeTermsNotAccepted,
              ),
              trailing: TextButton(
                onPressed: () async {
                  if (state.accepted) {
                    await save({'openRouterFreeAcceptedAt': null});
                  } else {
                    await reviewTerms(context, free);
                    reload();
                  }
                },
                child: Text(
                  state.accepted
                      ? context.words.settingsWithdraw
                      : context.words.settingsReview,
                ),
              ),
            ),
            ListTile(
              title: Text(context.words.settingsFreeModel),
              subtitle: Text(state.freeModel ?? 'Server’s choice'),
              trailing: const WpGlyph(Icons.chevron_right),
              onTap: () async {
                final name = await showPanel<String>(
                  context,
                  _FreeName(state.freeModel),
                );
                if (name != null && context.mounted) {
                  await save({
                    'openRouterFreeModel': name.isEmpty ? null : name,
                  });
                }
              },
            ),
          ] else if (connected)
            ConsentRow(spending, 'openrouter'),
        ],
      ),
    );
  }
}

class _FreeName extends StatefulWidget {
  const _FreeName(this.current);
  final String? current;
  @override
  State<_FreeName> createState() => _FreeNameState();
}

class _FreeNameState extends State<_FreeName> {
  late final input = TextEditingController(text: widget.current);
  @override
  void dispose() {
    input.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final name = input.text.trim();
    final valid = freeModelId.hasMatch(name);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        Text(
          context.words.settingsFreeModel,
          style: Theme.of(context).textTheme.titleLarge,
        ),
        Text(context.words.settingsFreeModelIntro),
        TextField(
          controller: input,
          autocorrect: false,
          enableSuggestions: false,
          onChanged: (_) => setState(() {}),
          decoration: InputDecoration(
            hintText: context.words.settingsFreeModelHint,
            errorText: name.isNotEmpty && !valid
                ? 'A free model’s name ends in :free.'
                : null,
          ),
        ),
        FilledButton(
          onPressed: valid && name != widget.current
              ? () => Navigator.pop(context, name)
              : null,
          child: Text(context.words.settingsUseThisModel),
        ),
        TextButton.icon(
          icon: const WpGlyph(Icons.open_in_new),
          label: Text(context.words.settingsFindFreeModels),
          onPressed: () => openProvider(
            context,
            Uri.parse('https://openrouter.ai/models?max_price=0'),
          ),
        ),
        if (widget.current != null)
          TextButton(
            onPressed: () => Navigator.pop(context, ''),
            child: Text(context.words.clientUseServerSChoice),
          ),
      ],
    );
  }
}
