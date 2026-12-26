import { Route, Routes } from 'react-router-dom'
import { Layout } from './components/Layout'
import { RequireAuth } from './auth/RequireAuth'
import { HomePage } from './pages/HomePage'
import { LoginPage } from './pages/LoginPage'
import { RegisterPage } from './pages/RegisterPage'
import { LogMealPage } from './pages/LogMealPage'
import { IngredientsPage } from './pages/IngredientsPage'
import { LogStoolPage } from './pages/LogStoolPage'
import { LogSymptomPage } from './pages/LogSymptomPage'
import { TimelinePage } from './pages/TimelinePage'
import { InsightsPage } from './pages/InsightsPage'
import { ExportPage } from './pages/ExportPage'
import { NotFoundPage } from './pages/NotFoundPage'

export default function App() {
  return (
    <Layout>
      <Routes>
        <Route path="/" element={<HomePage />} />
        <Route path="/login" element={<LoginPage />} />
        <Route path="/register" element={<RegisterPage />} />

        <Route
          path="/timeline"
          element={
            <RequireAuth>
              <TimelinePage />
            </RequireAuth>
          }
        />
        <Route
          path="/meals/new"
          element={
            <RequireAuth>
              <LogMealPage />
            </RequireAuth>
          }
        />
        <Route
          path="/ingredients"
          element={
            <RequireAuth>
              <IngredientsPage />
            </RequireAuth>
          }
        />
        <Route
          path="/stool/new"
          element={
            <RequireAuth>
              <LogStoolPage />
            </RequireAuth>
          }
        />
        <Route
          path="/symptoms/new"
          element={
            <RequireAuth>
              <LogSymptomPage />
            </RequireAuth>
          }
        />
        <Route
          path="/insights"
          element={
            <RequireAuth>
              <InsightsPage />
            </RequireAuth>
          }
        />
        <Route
          path="/export"
          element={
            <RequireAuth>
              <ExportPage />
            </RequireAuth>
          }
        />

        <Route
          path="/meals/:id/edit"
          element={
            <RequireAuth>
              <LogMealPage />
            </RequireAuth>
          }
        />
        <Route
          path="/stool/:id/edit"
          element={
            <RequireAuth>
              <LogStoolPage />
            </RequireAuth>
          }
        />
        <Route
          path="/symptoms/:id/edit"
          element={
            <RequireAuth>
              <LogSymptomPage />
            </RequireAuth>
          }
        />
        <Route path="*" element={<NotFoundPage />} />
      </Routes>
    </Layout>
  )
}
