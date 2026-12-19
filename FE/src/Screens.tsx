import { FormEvent, useState } from 'react';
import type { Color } from './api';
import { PIECE_GLYPHS } from './Board';

export function PasswordScreen({ error, onSubmit }: { error: string | null; onSubmit: (password: string) => void }) {
  const [password, setPassword] = useState('');
  const [invalid, setInvalid] = useState(false);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!/^[A-Za-z0-9]+$/.test(password)) {
      setInvalid(true);
      return;
    }
    setInvalid(false);
    onSubmit(password);
  };

  return (
    <div className="screen">
      <h1>Chess for Axel</h1>
      <form onSubmit={submit} className="stack">
        <label>
          Password
          <input type="password" value={password} onChange={(event) => setPassword(event.target.value)} autoFocus />
        </label>
        <button type="submit">Enter</button>
      </form>
      {invalid && <p className="error">Letters and digits only.</p>}
      {error && <p className="error">{error}</p>}
    </div>
  );
}

export function IdentityScreen({ onChoose }: { onChoose: (isAxel: boolean) => void }) {
  return (
    <div className="screen">
      <h1>Are you Axel?</h1>
      <div className="row">
        <button onClick={() => onChoose(true)}>Yes</button>
        <button onClick={() => onChoose(false)}>No</button>
      </div>
    </div>
  );
}

export function ColorPicker({ onPick, disabled }: { onPick: (color: Color) => void; disabled: boolean }) {
  return (
    <div className="row">
      <button disabled={disabled} onClick={() => onPick('white')}>
        {PIECE_GLYPHS.K} Play as White
      </button>
      <button disabled={disabled} onClick={() => onPick('black')}>
        {PIECE_GLYPHS.k} Play as Black
      </button>
    </div>
  );
}
