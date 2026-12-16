"""Deterministic system speech and in-context passages shared by both release readers."""
from intelligence_demo import STORY


SILENT_SPEECH = """
localStorage.setItem('wordperch.welcomed', '1');
const remote = {name:'Network',lang:'en-US',voiceURI:'network',localService:false,default:true};
const local = {name:'Installed',lang:'en-US',voiceURI:'device',localService:true,default:false};
window.events = [];
window.spoken = [];
window.voicesForTest = [remote, local];
window.installed = window.voicesForTest;
Object.defineProperty(window, 'SpeechSynthesisUtterance', {value:class extends EventTarget {
    constructor(text) { super(); this.text = text; }
}});
Object.defineProperty(window, 'speechSynthesis', {value:{
    getVoices: () => window.installed,
    speak: u => {
        window.spoken.push(u);
        window.events.push([u.voice?.voiceURI, u.text, u.rate]);
        u.onstart(new Event('start'));
    },
    cancel: () => window.events.push(['cancel'])
}});
"""


EVIDENCE = ("At first light Mara crossed the river alone.", "At the bridge Jory hung a bell above the door.",
            STORY, "On the hillside Mara waited until she heard the bell.",
            "Before noon Jory lit the lantern beside the water.")
