import { useState } from 'react';

export default function FavoriteButton({ name }: { name: string }) {
    const [favorite, setFavorite] = useState(false);
    return <button onClick={() => setFavorite(!favorite)}>{favorite ? `♥ ${name}` : `♡ ${name}`}</button>;
}
