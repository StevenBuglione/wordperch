import '../../domain/reading_models.dart';
import '../i18n/language.dart';

String taskName(ReaderStrings w, String task) => switch (task) {
  'explain' => w.optionsTaskExplain,
  'ask' => w.optionsTaskAsk,
  'recap' => w.optionsTaskRecap,
  'quiz' => w.optionsTaskQuiz,
  'xray' => w.optionsTaskXray,
  'word' => w.optionsTaskWord,
  'study_prompt' => w.optionsTaskStudyPrompt,
  'chapter_summary' => w.optionsTaskChapterSummary,
  'conversation' => w.optionsTaskConversation,
  'read_aloud' => w.optionsTaskReadAloud,
  _ => w.optionsTaskReading,
};

String modelTitle(ReaderStrings w, String title) => switch (title) {
  "ChatGPT's choice" => w.aiChatgptChooses,
  'Home voice' => w.aiHomeVoice,
  _ => title,
};

String modelName(ReaderStrings w, ModelSettings state, String id) =>
    switch (id) {
      'auto' => w.optionsAutomatic,
      'source' => w.optionsSourcesOnly,
      'inherit' => w.optionsUseDefault,
      _ => switch (state.find(id)) {
        final model? => modelTitle(w, model.label),
        null => w.optionsUnavailable,
      },
    };
