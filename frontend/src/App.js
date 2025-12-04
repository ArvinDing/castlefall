import { useEffect, useState } from "react";
import "./App.css";

function App() {
  const [messages, setMessages] = useState([]);
  const [name, setName] = useState("");
  const [room, setRoom] = useState("");
  const [round, setRound] = useState(0);
  const [roundOn, setRoundOn] = useState(false);

  const [words, setWords] = useState(["apple", "banana", "pear", "apple", "banana", "pear", "apple", "banana", "pear", "apple", "banana", "pear"]);
  const [yourWord, _setYourWord] = useState("");

  const [joined, setJoined] = useState(false);  // new state

  const [declarationStarted, _setDeclarationStarted] = useState(false); 
  const [timeLeft, _setTimeLeft] = useState(60); // 60 seconds


  const [players, setPlayers] = useState([
    { name: "arv", score: 1 },
    { name: "neil", score: 2 },
    { name: "suhas", score: 2 }
  ]); // track players in room

  useEffect(() => {
    if (room) {
      document.title = `Room ${room}`;
    } else {
      document.title = "Castlefall";
    }
  }, [room]);

  useEffect(() => {
    if (roundOn) return;
    _setYourWord("");
  }, [roundOn]);
 
  useEffect(() => {

    if (!joined || !name || !room ) return;  

    const events = new EventSource(`http://127.0.0.1:3000/events?name=${encodeURIComponent(name)}&room=${encodeURIComponent(room)}`);
    events.onmessage = (event) => {
      const info = JSON.parse(event.data);
      setMessages((prev) => [...prev, info]);
      if (info.type==="Join"){
        for (let p of players) {
          if (p.name===info.player){
            return; // player already exists
          }
        }
        setPlayers((players)=>[...players, { name: info.player, score: 0 }] );
      } else if (info.type==="RoundStart"){
        let assignments = info.assignments;
        for (const [player, word] of assignments) {
          if (player === name) {
            _setYourWord(word);
          }
        }
        setRoundOn(true);
        setRound(info.round_num);
      } else if (info.type==="StartDeclaration"){
        _setDeclarationStarted(true);
        _setTimeLeft(60);
      } else if (info.type=="ShotsFired"){
        setPlayers(info.players);
        _setDeclarationStarted(false);
        setRoundOn(false);
      }
      console.log("event", event);      
    };
    return () => events.close(); 
  }, [joined, name, room]);

  const joinRoom = async() => {
    console.log(`Joining: name=${name}, room=${room}`);

    try {
    // Make GET request with query params
      const response = await fetch(
        `http://127.0.0.1:3000/join?name=${encodeURIComponent(name)}&room=${encodeURIComponent(room)}`
      );

      if (!response.ok) {
        throw new Error(`Server error: ${response.status}`);
      }

      // If your server returns JSON data
      const data = await response.json();
      console.log("Server response:", data);
  
      setPlayers(data.players);
      setRound(data.round_num);
      setWords(data.word_list);
      setJoined(true);
    } catch (err) {
      console.error("Failed to join room:", err);
      alert("Failed to join room. Is the server running?");
    }
  };

  useEffect(() => {
    if (!declarationStarted) return;
    const id = setInterval(() => {
      _setTimeLeft(prev => {
        if (prev <= 1) {
          _setDeclarationStarted(false);
          return 0;
        }
        return prev - 1;
      });
    }, 1000);
    return () => clearInterval(id);
  }, [declarationStarted]);

  const startDeclaration = async() => {
    try {
      console.log("Declaration started");
      const response = await fetch (
        `http://127.0.0.1:3000/start_declaration?name=${encodeURIComponent(name)}&room=${encodeURIComponent(room)}`
      );

      if (!response.ok) {
        throw new Error(`Server error: ${response.status}`);
      }
      const data = await response.text();
      console.log("Server response:", data);
      _setDeclarationStarted(true);
      _setTimeLeft(60);
    } catch (err) {
      console.error("Failed to start declaration:", err);
      alert("Failed to start declaration.");
    }
  };

  const startRound = async() => {
    console.log("Start round");
    try {
      const response = await fetch (
        `http://127.0.0.1:3000/start_round?name=${encodeURIComponent(name)}&room=${encodeURIComponent(room)}`
      );
      if (!response.ok) {
        throw new Error(`Server error: ${response.status}`);
      }
      const data = await response.text();
      console.log("Server response:", data);
    } catch (err) {
      console.error("Failed to start round:", err);
      alert("Failed to start round.");
    }
  };

  const iWin = async () => {
    try {
      console.log("I win");
      const response = await fetch (
        `http://127.0.0.1:3000/shots_fired?name=${encodeURIComponent(name)}&room=${encodeURIComponent(room)}`
      );
      if (!response.ok) {
        throw new Error(`Server error: ${response.status}`);
      }
      const data = await response.text();
      console.log("Server response:", data);
      _setDeclarationStarted(false);
      setRoundOn(false);
    } catch (err) {
      console.error("Failed to declare win:", err);
      alert("Failed to declare win.");
    }
  };

  return (
    <div style={{ padding: "2rem" }}>
      
     
      {!joined ? (
        <div style={{ marginBottom: "2rem" }}>
          <h3> Castlefall </h3>
          <input
            placeholder="Name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            style={{ marginRight: "1rem" }}
          />
          <input
            placeholder="Room"
            value={room}
            onChange={(e) => setRoom(e.target.value)}
            style={{ marginRight: "1rem" }}
          />
          <button onClick={joinRoom}>Join</button>
        </div>
      ) : (
        <div>

          <h3 style={{ marginTop: "2rem" }}>Log</h3>
          <div className="messages-container">
            <ul>
              {messages.map((msg, i) => {
                if (msg.type==="Join") {
                  return <li key={i}>Player {msg.player} joined the game.</li>
                } else if (msg.type==="RoundStart") {
                  return <li key={i}>Player {msg.player} started Round {msg.round_num}.</li>
                } else if (msg.type==="StartDeclaration") {
                  return <li key={i}>Player {msg.player} started declaration.</li>
                } else if (msg.type==="ShotsFired") {
                  return <li key={i}>Player {msg.player} fired shots!</li>
                } else {
                  return <li key={i}>{msg}</li>
                }
              })}
            </ul>
          </div>

          <h3>Round {round}</h3>
          <h3>Players </h3>
          <div className="words-grid">
            {players.map(({ name, score }, i) => (
              <div
                key={i}
                className="word-item"
              >
                {name}: {score}
              </div>
            ))}
          </div>

          <h3>Words</h3>
          <div className="words-grid">
            {words.map((word, i) => (
              <div
                key={i}
                className="word-item"
              >
                {word}
              </div>
            ))}
          </div>

          <div>
            Your word is {yourWord}
          </div>

          <div
            style={{
              display: "flex",
              flexDirection: "column",
              alignItems: "flex-start" // aligns buttons to the left
            }}
          >
            {roundOn && !declarationStarted && (
              <button onClick={startDeclaration} className="button-modern">
                Start Declaration
              </button>
            )}
            {roundOn && (
              <button onClick={iWin} className="button-modern">
                Shot Fired
              </button> 
            )}
            {!roundOn && (
              <button onClick={startRound} className="button-modern">
                Start Round
              </button> 
            )}
          </div>

             
          {declarationStarted?(
            <div>Time left: {timeLeft} </div>) :(<div></div>)
          }
        </div>
      )}

    </div>
  );
}

export default App;
