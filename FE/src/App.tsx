import { useCallback, useEffect, useState } from 'react';
import { api, Color, GameState, MoveCoords, UnauthorizedError } from './api';
import { Board, PIECE_GLYPHS } from './Board';
import { clearCookie, getCookie, PASSWORD_COOKIE, PLAYER_COOKIE, renewCookie, setCookie } from './cookies';
import { ColorPicker, IdentityScreen, PasswordScreen } from './Screens';

type Stage = 'loading' | 'password' | 'identity' | 'game';

const POLL_INTERVAL_MS = 2000;

const opposite = (color: Color): Color => (color === 'white' ? 'black' : 'white');

const errorMessage = (error: unknown) => (error instanceof Error ? error.message : 'Something went wrong');

export default function App() {
  const [stage, setStage] = useState<Stage>('loading');
  const [state, setState] = useState<GameState | null>(null);
  const [selected, setSelected] = useState<{ x: number; y: number } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [passwordError, setPasswordError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const isAxel = getCookie(PLAYER_COOKIE) === 'axel';
  const myColor: Color = state?.axel_color ? (isAxel ? state.axel_color : opposite(state.axel_color)) : 'white';
  const myTurn = state?.status === 'playing' && state.side_to_move === myColor;

  const sendToPasswordScreen = useCallback((message: string | null) => {
    clearCookie(PASSWORD_COOKIE);
    setState(null);
    setPasswordError(message);
    setStage('password');
  }, []);

  const checkPassword = useCallback(async () => {
    try {
      setState(await api.state());
      setStage(getCookie(PLAYER_COOKIE) ? 'game' : 'identity');
    } catch (caught) {
      if (caught instanceof UnauthorizedError) {
        sendToPasswordScreen('Wrong password');
      } else {
        setPasswordError(errorMessage(caught));
        setStage('password');
      }
    }
  }, [sendToPasswordScreen]);

  useEffect(() => {
    renewCookie(PASSWORD_COOKIE);
    renewCookie(PLAYER_COOKIE);
    if (getCookie(PASSWORD_COOKIE) === null) {
      setStage('password');
    } else {
      void checkPassword();
    }
  }, [checkPassword]);

  const refresh = useCallback(async () => {
    try {
      setState(await api.state());
    } catch (caught) {
      if (caught instanceof UnauthorizedError) {
        sendToPasswordScreen('Wrong password');
      } else {
        setError(errorMessage(caught));
      }
    }
  }, [sendToPasswordScreen]);

  const gameId = state?.game_id ?? 0;
  const moveCount = state?.move_count ?? 0;

  useEffect(() => {
    if (stage !== 'game') return;
    const interval = setInterval(async () => {
      try {
        const { moved_on } = await api.movedOn(gameId, moveCount);
        if (moved_on) await refresh();
      } catch (caught) {
        if (caught instanceof UnauthorizedError) {
          sendToPasswordScreen('Wrong password');
        } else {
          setError(errorMessage(caught));
        }
      }
    }, POLL_INTERVAL_MS);
    return () => clearInterval(interval);
  }, [stage, refresh, sendToPasswordScreen, gameId, moveCount]);

  useEffect(() => {
    if (!myTurn) setSelected(null);
  }, [myTurn]);

  const run = async (action: () => Promise<GameState>) => {
    setBusy(true);
    setError(null);
    try {
      setState(await action());
    } catch (caught) {
      if (caught instanceof UnauthorizedError) {
        sendToPasswordScreen('Wrong password');
      } else {
        setError(errorMessage(caught));
      }
    } finally {
      setBusy(false);
    }
  };

  const targets = new Set(
    selected && state && myTurn
      ? state.legal_moves
          .filter((move) => move.from_x === selected.x && move.from_y === selected.y)
          .map((move) => `${move.to_x},${move.to_y}`)
      : []
  );

  const onSquareClick = (x: number, y: number) => {
    if (!state || !myTurn || busy) return;
    if (selected && targets.has(`${x},${y}`)) {
      const move: MoveCoords = { from_x: selected.x, from_y: selected.y, to_x: x, to_y: y };
      setSelected(null);
      void run(() => api.move(move));
      return;
    }
    const piece = state.board[y][x];
    const isOwnPiece = piece !== null && (piece === piece.toUpperCase()) === (myColor === 'white');
    setSelected(isOwnPiece ? { x, y } : null);
  };

  const submitPassword = async (password: string) => {
    setCookie(PASSWORD_COOKIE, password);
    setPasswordError(null);
    await checkPassword();
  };

  const choosePlayer = (axel: boolean) => {
    setCookie(PLAYER_COOKIE, axel ? 'axel' : 'other');
    setStage('game');
  };

  const changeIdentity = () => {
    clearCookie(PLAYER_COOKIE);
    setStage('identity');
  };

  const giveUp = () => {
    if (window.confirm('Give up this game? Your opponent wins.')) {
      void run(api.giveUp);
    }
  };

  if (stage === 'loading') return <div className="screen">Loading…</div>;
  if (stage === 'password') return <PasswordScreen error={passwordError} onSubmit={submitPassword} />;
  if (stage === 'identity') return <IdentityScreen onChoose={choosePlayer} />;
  if (!state) return null;

  const axelColor = state.axel_color ?? 'white';
  const opponentColor = opposite(myColor);
  const winnerName =
    state.winner === 'draw' ? 'Draw' : state.winner === axelColor ? 'Axel won' : 'Opponent won';

  const statusText =
    state.status === 'none'
      ? isAxel
        ? 'Pick a colour to start a game.'
        : 'Waiting for Axel to start a game.'
      : myTurn
        ? 'Your move'
        : "Opponent's move";

  const panel = (name: string, color: Color, captured: string[]) => (
    <div className="panel">
      <strong>{name}</strong> <span>({color})</span>
      <div className="captured">
        {captured.map((piece, index) => (
          <span key={index} className={piece === piece.toUpperCase() ? 'piece white-piece' : 'piece black-piece'}>
            {PIECE_GLYPHS[piece]}
          </span>
        ))}
      </div>
    </div>
  );

  const capturedByMe = isAxel ? state.captured_by_axel : state.captured_by_opponent;
  const capturedByOther = isAxel ? state.captured_by_opponent : state.captured_by_axel;

  return (
    <div className="game">
      <div className="game-main">
        {panel(isAxel ? 'Opponent' : 'Axel', opponentColor, capturedByOther)}
        <Board
          board={state.board}
          flipped={myColor === 'black'}
          selected={selected}
          lastMovedTo={state.last_moved_to}
          targets={targets}
          onSquareClick={onSquareClick}
          active={myTurn}
        />
        {panel(isAxel ? 'Axel' : 'Opponent', myColor, capturedByMe)}
      </div>

      <aside className="game-side">
        <div className="identity">
          <span>{isAxel ? 'You are Axel' : 'You are the opponent'}</span>
          <button className="link" onClick={changeIdentity}>
            Change who I am
          </button>
        </div>

        <p className={myTurn ? 'status your-turn' : 'status'}>{statusText}</p>
        {error && <p className="error">{error}</p>}

        {state.status === 'none' && isAxel && (
          <section className="start-game">
            <h2>Start a new game</h2>
            <ColorPicker disabled={busy} onPick={(color) => run(() => api.startGame(color))} />
          </section>
        )}

        {state.status === 'playing' && (
          <button className="danger" disabled={!myTurn || busy} onClick={giveUp}>
            Give up
          </button>
        )}
      </aside>

      {state.status === 'over' && (
        <div className="overlay">
          <div className="popup">
            <h2>{winnerName}</h2>
            {isAxel ? (
              <>
                <p>Start a new game:</p>
                <ColorPicker disabled={busy} onPick={(color) => run(() => api.startGame(color))} />
              </>
            ) : (
              <p>Waiting for Axel to start a new game.</p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
