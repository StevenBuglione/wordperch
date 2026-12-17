import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/personal.dart';
import 'device_controller.dart';

/// Choices are opaque tokens scoped to one list. Always ask the device to
/// save a preference before changing the displayed model.
class DeviceModels extends StatelessWidget {
  const DeviceModels(this.controller, this.reply, {super.key});
  final DeviceController controller;
  final DeviceAccount reply;

  String caption(bool missing) {
    switch (controller.busy) {
      case PersonalAction.listModels:
        return 'Checking this account with ChatGPT…';
      case PersonalAction.preferModel:
        return 'Saving on this device…';
      case PersonalAction.clearModel:
        return 'Clearing on this device…';
      default:
        break;
    }
    if (missing) {
      return 'Your saved model is unavailable. Choose another or clear the preference.';
    }
    if (reply.models case final List<PersonalChoice> rows) {
      return rows.isEmpty
          ? 'ChatGPT returned no visible models for this account.'
          : 'For this account on this device. Choosing a model won’t start a request.';
    }
    return switch (reply.notice) {
      'MODEL_LIMIT' =>
        'ChatGPT reported a limit. Check Manage usage before trying again.',
      'MODEL_ACCESS' =>
        'This account can’t list models. Check your plan or switch accounts.',
      'MODEL_LIST_FAILED' =>
        'Couldn’t check models. Try again when you’re connected.',
      'MODEL_LIST_CHANGED' =>
        'This list is out of date. Check available models again.',
      'MODEL_SAVED' => 'Preference saved for this account on this device.',
      'MODEL_CLEARED' =>
        'Preference cleared. Your reading settings are unchanged.',
      _ =>
        'Check available models with ChatGPT. No book text or notes are sent.',
    };
  }

  @override
  Widget build(BuildContext context) {
    final c = controller, rows = reply.models;
    final active = rows?.where((e) => e.selected).firstOrNull;
    final chosen = active?.title ?? reply.preferred;
    final busy = c.busy != null;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          container: true,
          expanded: rows != null,
          child: ListTile(
            title: Text(context.words.optionsPlanPreferred),
            subtitle: Text(chosen ?? 'No preference'),
            trailing: WpGlyph(
              rows == null ? Icons.chevron_right : Icons.expand_more,
            ),
            onTap: busy
                ? null
                : rows == null
                ? () => c.run(PersonalAction.listModels)
                : c.hide,
          ),
        ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
          child: Semantics(
            container: true,
            liveRegion: true,
            child: Text(
              caption(rows != null && chosen != null && active == null),
            ),
          ),
        ),
        if (rows != null) ...[
          for (final row in rows)
            Semantics(
              container: true,
              child: ListTile(
                title: Text(row.title),
                selected: row.selected,
                trailing: row.selected ? const WpGlyph(Icons.check) : null,
                onTap: busy
                    ? null
                    : row.selected
                    ? c.hide
                    : () =>
                          c.run(PersonalAction.preferModel, choice: row.choice),
              ),
            ),
        ],
        if (reply.preferred != null)
          TextButton(
            onPressed: busy ? null : () => c.run(PersonalAction.clearModel),
            child: Text(context.words.optionsPlanClear),
          ),
      ],
    );
  }
}
