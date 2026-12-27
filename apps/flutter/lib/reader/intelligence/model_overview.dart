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
import 'model_words.dart';

class ModelOverview extends StatelessWidget {
  const ModelOverview(
    this.state, {
    required this.shared,
    required this.choose,
    required this.features,
    required this.save,
    super.key,
  });
  final ModelSettings state;
  final bool shared;
  final VoidCallback choose, features;
  final Future<bool> Function(Json, {required bool reset}) save;
  Future<void> clear(BuildContext context) async {
    final confirmed = await confirmChange(
      context,
      (w) => w.settingsResetModelsTitle,
      (w) => w.settingsResetModelsBody,
      (w) => w.settingsReset,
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
    final gone = !auto && !source && state.isMissing(state.defaultModel);
    final canChoose =
        !shared && (state.models.any((m) => m.asDefault) || !auto && !source);
    final empty = auto && state.models.isEmpty;
    final title = source || empty
        ? context.words.optionsSourcesOnly
        : available
        ? model!.label
        : gone && model != null
        ? model.service
        : context.words.optionsModelUnavailable;
    final place = model?.service;
    final detail = source
        ? context.words.optionsDefaultSourceDetail
        : empty
        ? context.words.optionsDefaultNoModel
        : gone
        ? context.words.aiChoiceMissing
        : !available
        ? context.words.optionsDefaultSourcesAvailable
        : auto
        ? context.words.aiModelAutomatic(place)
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
                title: Text(modelTitle(context.words, model.label)),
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
            if (state.tasks.isNotEmpty ||
                state.models.any((m) => m.id.startsWith('account:')))
              SettingsItem(
                context.words.settingsByFeature,
                value: state.tasks.isEmpty
                    ? context.words.optionsUseDefault
                    : context.words.aiModelOverrides(
                        state.tasks.length,
                        state.tasks.length,
                      ),
                onTap: features,
              ),
          ]),
          SettingsList([
            for (final id in missing)
              SettingsItem(
                context.words.settingsUnavailableFavorite(
                  state.favorites.indexOf(id) + 1,
                ),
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
