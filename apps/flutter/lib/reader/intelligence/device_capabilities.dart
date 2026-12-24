import 'package:material_ui/material_ui.dart';

import '../../data/personal.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class DeviceCapabilities extends StatefulWidget {
  const DeviceCapabilities(this.provider, {super.key});
  final PersonalProvider provider;

  @override
  State<DeviceCapabilities> createState() => _DeviceCapabilitiesState();
}

class _DeviceCapabilitiesState extends State<DeviceCapabilities> {
  bool expanded = false;
  @override
  Widget build(BuildContext context) {
    final chat = widget.provider == PersonalProvider.chatgpt;
    final rows = {
      'Text': 'Input and output',
      'Images': chat ? 'Input only' : 'Input and output',
      'Voice': chat ? 'Unsupported' : 'Recorded audio',
    };
    return Semantics(
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(20),
          Row(
            children: [
              const WpGlyph(Icons.lock_outline, size: 18),
              gap(10),
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(
                    context.words.optionsReadingAccess,
                    16,
                    bold: true,
                    phone: PhoneText.body,
                  ),
                ),
              ),
              Flexible(child: text(context.words.commonOff, 15, color: muted)),
            ],
          ),
          gap(10),
          text(
            context.words.optionsReadingAccessLocal,
            14,
            color: muted,
            height: 1.4,
            phone: PhoneText.second,
          ),
          Semantics(
            container: true,
            button: true,
            expanded: expanded,
            child: ListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(context.words.optionsModelCapabilities),
              trailing: WpGlyph(
                expanded ? Icons.expand_less : Icons.expand_more,
              ),
              onTap: () => setState(() => expanded = !expanded),
            ),
          ),
          AnimatedSize(
            duration: motion(context, 180),
            curve: curve,
            alignment: Alignment.topCenter,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (expanded) ...[
                  for (final row in rows.entries)
                    Semantics(
                      container: true,
                      child: MergeSemantics(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(vertical: 6),
                          child: Row(
                            children: [
                              Expanded(flex: 5, child: text(row.key, 15)),
                              Expanded(
                                flex: 7,
                                child: text(
                                  row.value,
                                  14,
                                  color: muted,
                                  phone: PhoneText.second,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  gap(10),
                  text(
                    chat
                        ? context
                              .words
                              .clientEligibleModelsCanReadImagesAndReply
                        : context
                              .words
                              .clientTextImagesAndRecordedAudioDependOn,
                    14,
                    color: muted,
                    height: 1.38,
                    phone: PhoneText.second,
                  ),
                  gap(12),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}
