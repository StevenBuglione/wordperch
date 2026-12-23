import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/reading_models.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../panel_row.dart';
import '../settings/item.dart';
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
    final confirmed = await confirmChange(
      context,
      context.words.settingsResetModelsTitle,
      context.words.settingsResetModelsBody,
      context.words.settingsReset,
    );
    if (confirmed && context.mounted) await save({}, reset: true);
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
    final model = state.effective;
    final available = model?.asDefault == true;
    final canChoose =
        !shared && (state.models.any((m) => m.asDefault) || !auto && !source);
    final empty = auto && state.models.isEmpty;
    final title = source || empty
        ? 'Sources only'
        : available
        ? model!.label
        : 'Model unavailable';
    final place = model?.server == true ? 'On this server' : model?.service;
    final detail = source
        ? 'Read directly from the book'
        : empty
        ? 'No model connected'
        : !available
        ? 'Sources are still available'
        : auto
        ? 'Automatic · $place'
        : place!;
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
        ] else if (!displayOf(context).mobile) ...[
          SettingsList([
            if ({'restricted', 'offline'}.contains(state.localState))
              SettingsItem(
                context.words.settingsServerModels,
                value: state.localState == 'offline'
                    ? context.words.settingsOffline
                    : context.words.clientRestricted,
                onTap: reload,
              ),
            if (!{
                  'restricted',
                  'offline',
                  'unconfigured',
                }.contains(state.localState) ||
                state.tasks.isNotEmpty ||
                state.models.any((m) => m.id.startsWith('account:')))
              SettingsItem(
                context.words.settingsByFeature,
                value: state.tasks.isEmpty
                    ? context.words.optionsUseDefault
                    : '${state.tasks.length} overrides',
                onTap: features,
              ),
          ]),
          SettingsList([
            for (final id in missing)
              SettingsItem(
                'Unavailable favorite ${state.favorites.indexOf(id) + 1}',
                value: context.words.commonRemove,
                onTap: () => favorite(id, false),
              ),
            for (final item in ranked)
              SettingsSwitch(
                item.label,
                state.favorites.contains(item.id),
                (on) => favorite(item.id, on),
                detail: item.ready ? null : context.words.settingsOffline,
              ),
          ], title: context.words.settingsFavorites),
          if ((missing.isNotEmpty || ranked.isNotEmpty) &&
              state.automatic != null &&
              state.models.length > 1)
            SettingsList([
              SettingsSwitch(
                context.words.settingsRankFavorites,
                state.rankFavorites,
                (on) => save({'rankFavorites': on}, reset: false),
                detail: context.words.settingsRankFavoritesNote,
              ),
            ]),
          if (state.resettable)
            SettingsList([
              SettingsItem(
                context.words.settingsResetModels,
                action: SettingAction.destructive,
                onTap: () => clear(context),
              ),
            ]),
        ],
      ],
    );
  }
}
