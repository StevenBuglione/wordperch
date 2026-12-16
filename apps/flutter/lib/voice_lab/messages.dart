import 'session.dart';
import 'turn.dart';

extension VoiceMessages on VoiceSession {
  String get title => practice ? 'Voice practice' : 'ChatGPT voice';
  String get status => switch (account) {
    'connecting' => practice ? 'Preparing practice…' : 'Waiting for ChatGPT…',
    'connected' when practice =>
      active ? 'Offline • Microphone off' : 'Practice ready',
    'connected' =>
      active && mode == 'sample'
          ? 'Codex • Microphone off'
          : 'Signed in with Codex',
    'ending' => practice ? 'Ending practice…' : 'Signing out of Codex…',
    'ended' => practice ? 'Practice ended' : 'Signed out of Codex',
    'unknown' => practice ? 'Practice interrupted' : 'Sign-out unconfirmed',
    _ => practice ? 'Offline • Sample book' : 'Codex App Server • Preview',
  };

  String get headline {
    if (reviewing) {
      return pending ? 'Checking your bookmark…' : 'Removing your bookmark…';
    }
    if (receipt == Receipt.removed) return 'Bookmark removed';
    if (receipt == Receipt.removalUnknown) return 'Removal unconfirmed';
    if (recovered) return 'Bookmark verified in The Lantern';
    if (pending && !active) return 'Voice stopped • Save unconfirmed';
    return switch (phase) {
      Phase.ready => switch (account) {
        'connecting' when !practice => 'Continue in your browser',
        'ending' || 'ended' => 'Voice stayed off',
        'unknown' =>
          practice ? 'Practice ended early' : 'Check your ChatGPT account',
        'connected' => '“Please add a bookmark here.”',
        _ => 'Try a bookmark in The Lantern',
      },
      Phase.starting => 'Connecting to your voice session…',
      Phase.listening =>
        mode == 'mic'
            ? 'Say “Please add a bookmark here” or “Cancel”'
            : 'Listening to the sample…',
      Phase.saving => 'Saving your place…',
      Phase.reply when spoken => 'Bookmark saved • Checking reply…',
      Phase.speaking => 'Bookmark saved • Playing reply',
      Phase.stopped when withdrawn => 'Cancelled • No bookmark added',
      Phase.stopped when interrupted => 'Reply stopped • Bookmark saved',
      Phase.stopped => 'Voice stopped',
      Phase.failed when !saved => 'Session ended without a verified bookmark.',
      Phase.reply ||
      Phase.complete ||
      Phase.failed => 'Bookmark saved in The Lantern',
    };
  }

  String get detail {
    if (account == 'unknown' && practice) {
      return 'No account was used. You can close this preview.';
    }
    if (idle && !connected) {
      return switch (account) {
        'unknown' =>
          'We couldn’t confirm sign-out. Check your active sessions in ChatGPT.',
        'connecting' =>
          practice
              ? 'Preparing a temporary book. No account is needed.'
              : 'Return here after signing in. Your microphone is off and nothing will play until you choose to start.',
        'ending' ||
        'ended' => 'No audio request was made. You can close this preview.',
        _ =>
          practice
              ? 'Practice connecting, saving your place and signing out. No account or microphone needed.'
              : 'Sign in for one voice session. Starting voice may use your plan or credits. Your library stays private.',
      };
    }
    if (receipt == Receipt.removed) {
      return 'Your reading position is unchanged. Voice is off.';
    }
    if (receipt == Receipt.removalUnknown) {
      return 'Check your bookmarks in The Lantern. WordPerch won’t repeat the removal.';
    }
    if (pending && expired) {
      return 'The receipt has expired. Check your bookmarks in The Lantern.';
    }
    if (pending && retry) {
      return 'Couldn’t reach the server. Check again when you’re online.';
    }
    if (pending && !active) {
      return 'Check the original save without repeating the command or restarting voice.';
    }
    if (receipt == Receipt.unavailable) {
      return 'WordPerch couldn’t verify this action. Check your bookmarks in The Lantern.';
    }
    if (recovered) {
      return 'The original save was confirmed. No more audio will play.';
    }
    if (interrupted) {
      return 'Your bookmark is in The Lantern. No more audio will play.';
    }
    return switch (phase) {
      Phase.failed when saved && !spoken =>
        'Your bookmark was verified. The connection ended.',
      Phase.failed when saved =>
        'WordPerch checked your bookmark. We couldn’t verify the spoken reply. No need to repeat the command.',
      Phase.failed => 'The sample has ended. No automatic retry was made.',
      Phase.stopped when withdrawn =>
        'Voice stopped. Your reading place is unchanged.',
      Phase.stopped =>
        'The voice session ended. The sample book closes with this preview.',
      Phase.complete =>
        'Session ended. This sample book and its bookmark disappear when you close the preview.',
      Phase.reply =>
        spoken
            ? 'Your place is saved. You can stop without waiting for a spoken reply.'
            : 'On-screen confirmation only.',
      Phase.speaking =>
        'Your bookmark is in The Lantern. You can stop playback at any time.',
      _ => switch (mode) {
        'mic' =>
          'One request in a sample book. OpenAI receives up to 15 seconds of microphone audio. Uses your plan or credits.',
        'offline' =>
          'One bookmark in a temporary book. No account, microphone or credits.',
        _ =>
          'OpenAI receives this sample audio using your ChatGPT plan or credits. Your microphone stays off.',
      },
    };
  }
}
