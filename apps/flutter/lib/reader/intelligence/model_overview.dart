import 'package:flutter/material.dart';
import '../../data/api.dart';
import '../../data/reading_models.dart';
import '../panel_row.dart';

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
        title: const Text('Reset model choices?'),
        content: const Text(
          'Use sources only for every feature and clear your favorites. Connected accounts and saved work stay in place.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(c),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(c, true),
            child: const Text('Reset'),
          ),
        ],
      ),
    );
    if (confirmed == true && context.mounted) await save({}, reset: true);
  }

  void favorite(String id, bool on) {
    save({
      'favorites': [
        for (final item in state.favorites)
          if (item != id) item,
        if (on) id,
      ],
    }, reset: false);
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
        PanelRow(
          ListTile(
            title: Text(title),
            subtitle: Text(detail),
            leading: Icon(available ? Icons.memory : Icons.menu_book_outlined),
            trailing: canChoose ? const Icon(Icons.chevron_right) : null,
            onTap: canChoose ? choose : null,
          ),
        ),
        if (shared) ...[
          const PanelRow(
            ListTile(
              title: Text('Available on this TV'),
              subtitle: Text(
                'Change defaults in Intelligence on your phone or computer. Accounts and activity stay private.',
              ),
            ),
          ),
          for (final model in state.models)
            PanelRow(
              ListTile(
                title: Text(model.label),
                subtitle: Text(model.usable ? 'Ready' : 'Unavailable'),
              ),
            ),
          const PanelRow(
            ListTile(
              title: Text('Sources only'),
              subtitle: Text('Always available'),
            ),
          ),
        ] else ...[
          if ({'restricted', 'offline'}.contains(state.localState))
            ListTile(
              title: const Text('Server models'),
              subtitle: Text(
                state.localState == 'offline' ? 'Offline' : 'Restricted',
              ),
              trailing: const Icon(Icons.refresh),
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
              title: const Text('By feature'),
              subtitle: Text(
                state.tasks.isEmpty
                    ? 'Use default'
                    : '${state.tasks.length} overrides',
              ),
              trailing: const Icon(Icons.chevron_right),
              onTap: features,
            ),
          if (missing.isNotEmpty || ranked.isNotEmpty) ...[
            Semantics(
              header: true,
              child: const ListTile(title: Text('Favorites')),
            ),
            if (state.automatic != null && state.models.length > 1)
              SwitchListTile(
                title: const Text('Use favorites for Automatic'),
                subtitle: const Text(
                  'Start with your first authorized favorite. Choices for a specific task still apply.',
                ),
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
                  child: const Text('Remove'),
                ),
              ),
            for (final item in ranked)
              SwitchListTile(
                title: Text(item.label),
                subtitle: item.ready ? null : const Text('Offline'),
                value: state.favorites.contains(item.id),
                onChanged: (on) => favorite(item.id, on),
              ),
          ],
          if (state.resettable)
            ListTile(
              title: const Text('Reset model choices'),
              onTap: () => clear(context),
            ),
        ],
      ],
    );
  }
}
