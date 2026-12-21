import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reading_models.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../panel_row.dart';
import '../settings/phone_rows.dart';

class ModelOverview extends StatelessWidget {
  const ModelOverview(
    this.state, {
    required this.shared,
    required this.choose,
    required this.features,
    required this.save,
    required this.reload,
    super.key,
  });
  final ModelSettings state;
  final bool shared;
  final VoidCallback choose, features, reload;
  final Future<bool> Function(Json, {required bool reset}) save;
  Future<void> clear(BuildContext context) async {
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        title: Text(context.words.settingsResetModelsTitle),
        content: Text(context.words.settingsResetModelsBody),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c),
            child: Text(context.words.commonCancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(c, true),
            child: Text(context.words.settingsReset),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) await save({}, reset: true);
  }

  void favorite(String id, bool on) {
    unawaited(
      save({
        'favorites': [
          for (final item in state.favorites)
            if (item != id) item,
          if (on) id,
        ],
      }, reset: false),
    );
  }

  @override
  Widget build(BuildContext context) {
    final auto = state.defaultModel == 'auto',
        source = state.defaultModel == 'source';
    final model = state.find(auto ? state.autoId : state.defaultModel);
    final available = model?.asDefault == true;
    final canChoose =
        !shared && (state.models.any((m) => m.asDefault) || !auto && !source);
    final empty = auto && state.models.isEmpty;
    final title = source || empty
        ? 'Sources only'
        : available
        ? model!.label
        : 'Model unavailable';
    final detail = source
        ? 'Read directly from the book'
        : empty
        ? 'No model connected'
        : !available
        ? 'Sources are still available'
        : auto
        ? 'Automatic · On this server'
        : 'On this server';
    final missing = state.favorites.where((id) => state.find(id) == null);
    final ranked = state.ranked.where(
      (m) => m.usable || state.favorites.contains(m.id),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (displayOf(context).mobile)
          PhoneGroup(
            [
              PhoneRow(
                title,
                leading: WpGlyph(
                  available ? Icons.memory : Icons.menu_book_outlined,
                ),
                onTap: canChoose ? choose : null,
              ),
            ],
            title: context.words.settingsDefaultModel,
            footer: detail,
          )
        else
          PanelRow(
            ListTile(
              title: Text(title),
              subtitle: Text(detail),
              leading: WpGlyph(
                available ? Icons.memory : Icons.menu_book_outlined,
              ),
              trailing: canChoose ? const WpGlyph(Icons.chevron_right) : null,
              onTap: canChoose ? choose : null,
            ),
          ),
        if (shared) ...[
          PanelRow(
            ListTile(
              title: Text(context.words.settingsAvailableTv),
              subtitle: Text(context.words.settingsAvailableTvNote),
            ),
          ),
          for (final model in state.models)
            PanelRow(
              ListTile(
                title: Text(model.label),
                subtitle: Text(
                  model.usable
                      ? context.words.settingsReady
                      : context.words.optionsUnavailable,
                ),
              ),
            ),
          PanelRow(
            ListTile(
              title: Text(context.words.optionsSourcesOnly),
              subtitle: Text(context.words.settingsAlwaysAvailable),
            ),
          ),
        ] else ...[
          if ({'restricted', 'offline'}.contains(state.localState))
            ListTile(
              title: Text(context.words.settingsServerModels),
              subtitle: Text(
                state.localState == 'offline'
                    ? context.words.settingsOffline
                    : context.words.clientRestricted,
              ),
              trailing: const WpGlyph(Icons.refresh),
              onTap: reload,
            ),
          if (!{
                'restricted',
                'offline',
                'unconfigured',
              }.contains(state.localState) ||
              state.tasks.isNotEmpty ||
              state.models.any((m) => m.id.startsWith('account:')))
            ListTile(
              title: Text(context.words.settingsByFeature),
              subtitle: Text(
                state.tasks.isEmpty
                    ? context.words.optionsUseDefault
                    : '${state.tasks.length} overrides',
              ),
              trailing: const WpGlyph(Icons.chevron_right),
              onTap: features,
            ),
          if (missing.isNotEmpty || ranked.isNotEmpty) ...[
            Semantics(
              header: true,
              child: ListTile(title: Text(context.words.settingsFavorites)),
            ),
            if (state.automatic != null && state.models.length > 1)
              SwitchListTile(
                title: Text(context.words.settingsRankFavorites),
                subtitle: Text(context.words.settingsRankFavoritesNote),
                value: state.rankFavorites,
                onChanged: (on) => save({'rankFavorites': on}, reset: false),
              ),
            for (final id in missing)
              ListTile(
                title: Text(
                  'Unavailable favorite ${state.favorites.indexOf(id) + 1}',
                ),
                trailing: TextButton(
                  onPressed: () => favorite(id, false),
                  child: Text(context.words.commonRemove),
                ),
              ),
            for (final item in ranked)
              SwitchListTile(
                title: Text(item.label),
                subtitle: item.ready
                    ? null
                    : Text(context.words.settingsOffline),
                value: state.favorites.contains(item.id),
                onChanged: (on) => favorite(item.id, on),
              ),
          ],
          if (state.resettable)
            ListTile(
              title: Text(context.words.settingsResetModels),
              onTap: () => clear(context),
            ),
        ],
      ],
    );
  }
}
